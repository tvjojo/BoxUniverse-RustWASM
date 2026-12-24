//! stdio JSON-RPC 2.0 循环（MCP 2024-11-05）。
//!
//! 一行一条消息。实现：initialize / 通知（不回包）/ ping / tools/list / tools/call /
//! resources/list / resources/templates/list / resources/read / prompts/list / prompts/get。
//! 工具结果以 text(JSON) 内容块返回，与舰队（universe-mcp / p2d / fx2d / 3dbuild）一致。
//!
//! stdout 只允许出现 JSON-RPC 消息：本模块不往 stdout 打任何诊断信息。

use crate::surface;
use crate::{call_tool, PKG_VERSION, PROTOCOL_VERSION, SERVER_NAME};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// 本服务的实现在这些协议版本下方法集完全一致：客户端请求其中之一就原样回显，
/// 请求别的（更老的）版本则回基线版本。
const KNOWN_VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

pub fn negotiate_version(requested: Option<&str>) -> &'static str {
    KNOWN_VERSIONS
        .iter()
        .copied()
        .find(|known| Some(*known) == requested)
        .unwrap_or(PROTOCOL_VERSION)
}

pub fn serve_stdio() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(response) = handle_line(line) {
            let _ = writeln!(out, "{response}");
            let _ = out.flush();
        }
    }
}

fn error(id: Value, code: i64, message: impl Into<String>) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } }).to_string()
}

/// 处理一行请求；通知（无 id）返回 `None`。坏 JSON 回 JSON-RPC 错误（id = null）。
pub fn handle_line(line: &str) -> Option<String> {
    let request: Value = match serde_json::from_str(line) {
        Ok(value @ Value::Object(_)) => value,
        Ok(_) => return Some(error(Value::Null, -32600, "invalid request: 请求必须是 JSON 对象（不支持批量请求）")),
        Err(e) => return Some(error(Value::Null, -32700, format!("parse error: {e}"))),
    };
    let id = request.get("id").cloned();
    if request["jsonrpc"] != "2.0" {
        let id = id?;
        return Some(error(id, -32600, "invalid request: jsonrpc 必须是 \"2.0\""));
    }
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        // 没有 method 的不是通知：是坏请求。
        let id = id?;
        return Some(error(id, -32600, "invalid request: 缺少 method"));
    };
    // 通知（无 id）：按规范不回响应。
    let id = id?;
    let params = request.get("params").cloned().unwrap_or(json!({}));
    let result = match method {
        "initialize" => json!({
            "protocolVersion": negotiate_version(params.pointer("/protocolVersion").and_then(Value::as_str)),
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false },
            },
            "instructions": surface::INSTRUCTIONS,
            "serverInfo": { "name": SERVER_NAME, "version": PKG_VERSION }
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": crate::tool_specs() }),
        "resources/list" => surface::list_resources(),
        "resources/templates/list" => surface::list_templates(),
        "prompts/list" => surface::list_prompts(),
        "resources/read" => {
            let uri = params.pointer("/uri").and_then(Value::as_str).unwrap_or("");
            if uri.is_empty() {
                return Some(error(id, -32602, "invalid params: resources/read 需要 params.uri"));
            }
            match surface::read_resource(uri) {
                Ok((mime, text)) => json!({ "contents": [ { "uri": uri, "mimeType": mime, "text": text } ] }),
                Err(e) => return Some(error(id, -32002, e)),
            }
        }
        "prompts/get" => {
            let name = params.pointer("/name").and_then(Value::as_str).unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            match surface::get_prompt(name, &arguments) {
                Ok(value) => value,
                Err(e) => return Some(error(id, -32602, e)),
            }
        }
        "tools/call" => match tools_call(&params) {
            Ok(result) => result,
            Err(message) => return Some(error(id, -32602, message)),
        },
        other => return Some(error(id, -32601, format!("method not found: {other}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
}

/// `found: false` 的结果（查不到能力 / 符号）按工具错误上报，客户端与模型都不会误以为拿到了东西。
fn is_error_result(result: &Value) -> bool {
    result.get("found").and_then(Value::as_bool) == Some(false)
}

/// 工具调用本身出错（缺 name / arguments 不是对象）才是协议层错误；
/// 工具内部报错走 `isError: true` 的结果，让模型看到原因并自行调整。
fn tools_call(params: &Value) -> Result<Value, String> {
    let name = params.pointer("/name").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() {
        return Err("invalid params: tools/call 需要 params.name".into());
    }
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    if !arguments.is_object() {
        return Err("invalid params: arguments 必须是对象".into());
    }
    Ok(match call_tool(name, &arguments) {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default() }],
            "isError": is_error_result(&value)
        }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(request: &str) -> Value {
        serde_json::from_str(&handle_line(request).expect("请求应有响应")).unwrap()
    }

    #[test]
    fn initialize_negotiates_the_protocol_version() {
        let init = roundtrip(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);
        assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(init["result"]["serverInfo"]["name"], SERVER_NAME);
        assert_eq!(init["result"]["serverInfo"]["version"], PKG_VERSION);
        assert_eq!(init["result"]["capabilities"]["tools"]["listChanged"], false);
        assert!(init["result"]["instructions"].as_str().unwrap().contains("状态只认工具返回"));

        for known in KNOWN_VERSIONS {
            let request = format!(r#"{{"jsonrpc":"2.0","id":2,"method":"initialize","params":{{"protocolVersion":"{known}"}}}}"#);
            assert_eq!(roundtrip(&request)["result"]["protocolVersion"], *known);
        }
        let old = r#"{"jsonrpc":"2.0","id":3,"method":"initialize","params":{"protocolVersion":"2024-10-07"}}"#;
        assert_eq!(roundtrip(old)["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(negotiate_version(None), PROTOCOL_VERSION);
    }

    #[test]
    fn every_advertised_method_answers() {
        let listed = roundtrip(r#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#);
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 15);
        assert!(tools.iter().all(|t| t.pointer("/annotations/readOnlyHint") == Some(&Value::Bool(true))));
        assert_eq!(roundtrip(r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#)["result"], json!({}));
        let resources = roundtrip(r#"{"jsonrpc":"2.0","id":6,"method":"resources/list"}"#);
        let first = resources["result"]["resources"][0]["uri"].as_str().unwrap().to_string();
        let read = roundtrip(&format!(r#"{{"jsonrpc":"2.0","id":7,"method":"resources/read","params":{{"uri":"{first}"}}}}"#));
        assert!(read["result"]["contents"][0]["text"].as_str().unwrap().contains("\"name\""));
        assert_eq!(roundtrip(r#"{"jsonrpc":"2.0","id":8,"method":"resources/templates/list"}"#)["result"]["resourceTemplates"].as_array().unwrap().len(), 3);
        let prompts = roundtrip(r#"{"jsonrpc":"2.0","id":9,"method":"prompts/list"}"#);
        let prompt = prompts["result"]["prompts"][0]["name"].as_str().unwrap().to_string();
        let rendered = roundtrip(&format!(r#"{{"jsonrpc":"2.0","id":10,"method":"prompts/get","params":{{"name":"{prompt}","arguments":{{"goal":"example"}}}}}}"#));
        assert_eq!(rendered["result"]["messages"][0]["role"], "user");
    }

    #[test]
    fn tools_call_reports_tool_errors_without_breaking_the_session() {
        let ok = roundtrip(r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"engine_overview","arguments":{}}}"#);
        assert_eq!(ok["result"]["isError"], false);
        let payload: Value = serde_json::from_str(ok["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(payload["capabilities"].is_object());

        let unknown = roundtrip(r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"nope"}}"#);
        assert_eq!(unknown["result"]["isError"], true);
        assert!(unknown["result"]["content"][0]["text"].as_str().unwrap().contains("unknown tool"));

        // 缺参数：工具内部报错，带原因，isError。
        let missing = roundtrip(r#"{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"api_search","arguments":{}}}"#);
        assert_eq!(missing["result"]["isError"], true);
        // 查不到：found:false 也按错误上报。
        let absent = roundtrip(r#"{"jsonrpc":"2.0","id":14,"method":"tools/call","params":{"name":"capability_get","arguments":{"id":"render.nope"}}}"#);
        assert_eq!(absent["result"]["isError"], true);
        // 协议层错误才走 JSON-RPC error。
        let bad = roundtrip(r#"{"jsonrpc":"2.0","id":15,"method":"tools/call","params":{}}"#);
        assert_eq!(bad["error"]["code"], -32602);
        let bad_args = roundtrip(r#"{"jsonrpc":"2.0","id":16,"method":"tools/call","params":{"name":"ping","arguments":[]}}"#);
        assert_eq!(bad_args["error"]["code"], -32602);
    }

    #[test]
    fn notifications_bad_json_and_unknown_methods() {
        // 通知无响应（客户端握手时会发）。
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7}}"#).is_none());
        assert_eq!(roundtrip(r#"{"jsonrpc":"2.0","id":17,"method":"bogus"}"#)["error"]["code"], -32601);
        assert_eq!(roundtrip_error(r#"{"jsonrpc":"2.0","id":18}"#), -32600);
        assert_eq!(roundtrip_error(r#"{"jsonrpc":"1.0","id":19,"method":"ping"}"#), -32600);
        assert_eq!(roundtrip_error(r#"[{"jsonrpc":"2.0","id":20,"method":"ping"}]"#), -32600);
        let parse = roundtrip(r#"{"jsonrpc":"2.0","id":{"broken":"#);
        assert_eq!(parse["error"]["code"], -32700);
        assert!(parse["id"].is_null());
        // 字符串 id 原样回显。
        assert_eq!(roundtrip(r#"{"jsonrpc":"2.0","id":"abc","method":"ping"}"#)["id"], "abc");
    }

    fn roundtrip_error(request: &str) -> i64 {
        roundtrip(request)["error"]["code"].as_i64().unwrap()
    }
}
