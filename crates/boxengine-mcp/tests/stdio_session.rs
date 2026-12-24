//! 真实 stdio 会话：起一个 `boxengine-mcp` 子进程，按 MCP 客户端的顺序走一遍
//! initialize → notifications/initialized → tools/list → tools/call → resources/read →
//! prompts/get → 未知方法 → 退出。
//!
//! 单元测试直调函数，这里验证的是**进程边界**：一行一条 JSON-RPC、stdout 只有 JSON、
//! 通知不回包、工具错误不破坏会话、`--once` 与 `--tools` 的退出码。

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};

struct Session {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    next_id: u64,
}

impl Session {
    fn start(args: &[&str]) -> Session {
        let mut command = Command::new(env!("CARGO_BIN_EXE_boxengine-mcp"));
        command
            .args(args)
            .env("BOXENGINE_ROOT", repo_root())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("spawn boxengine-mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Session { child, stdin, stdout, next_id: 1 }
    }

    /// 发一行，读一行；返回解析后的响应。通知（无 id）不要用这个。
    fn request(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        let id = self.next_id;
        self.next_id += 1;
        let line = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let value: serde_json::Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("非 JSON 响应 {line:?}: {e}"));
        assert_eq!(value["id"], serde_json::json!(id), "响应 id 应对上请求: {value}");
        value
    }

    fn notify(&mut self, method: &str) {
        writeln!(self.stdin, r#"{{"jsonrpc":"2.0","method":"{method}"}}"#).unwrap();
        self.stdin.flush().unwrap();
    }

    /// 发一条请求但不读——用来证明通知后面紧跟的请求仍能正常响应。
    fn send_raw(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn read_line(&mut self) -> String {
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        line
    }

    fn close(mut self) {
        drop(self.stdin);
        let status = self.child.wait().unwrap();
        assert!(status.success(), "服务进程应以 0 退出: {status:?}");
    }
}

fn repo_root() -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_string_lossy().to_string()
}

#[test]
fn full_stdio_session() {
    let mut session = Session::start(&[]);

    // 1. initialize（客户端用 2025-06-18；服务端认得就回显）
    let init = session.request("initialize", serde_json::json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": { "name": "stdio-session-test", "version": "0" }
    }));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "boxengine-mcp");
    assert!(init["result"]["instructions"].as_str().unwrap().contains("状态只认工具返回"));

    // 2. 通知不回包：随后发一个请求，读到的必须是它自己的响应（id 对得上）。
    session.notify("notifications/initialized");
    let ping = session.request("ping", serde_json::json!({}));
    assert_eq!(ping["result"], serde_json::json!({}));

    // 3. tools/list：15 个工具，全部只读、带标题
    let tools = session.request("tools/list", serde_json::json!({}));
    let list = tools["result"]["tools"].as_array().unwrap();
    assert_eq!(list.len(), 15);
    assert!(list.iter().all(|t| t["annotations"]["readOnlyHint"] == true && t["title"].is_string()));

    // 4. tools/call：真实数据、结构化 content
    let call = session.request("tools/call", serde_json::json!({
        "name": "capabilities_query",
        "arguments": { "status": "real", "limit": 3 }
    }));
    assert_eq!(call["result"]["isError"], false);
    let payload: serde_json::Value = serde_json::from_str(call["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(payload["source"], "live", "设置 BOXENGINE_ROOT 后应读磁盘");
    assert_eq!(payload["capabilities"].as_array().unwrap().len(), 3);

    // 5. 工具错误：不破坏会话，带可操作信息
    let bad = session.request("tools/call", serde_json::json!({ "name": "api_search", "arguments": {} }));
    assert_eq!(bad["result"]["isError"], true);
    assert!(bad["result"]["content"][0]["text"].as_str().unwrap().contains("query"));

    // 6. resources：列表 → 读一个 → 模板读一个
    let resources = session.request("resources/list", serde_json::json!({}));
    assert_eq!(resources["result"]["resources"].as_array().unwrap().len(), 11);
    let read = session.request("resources/read", serde_json::json!({ "uri": "boxengine://boundaries" }));
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("玩法包的边界"), "边界资源应含新条目");
    let via_template = session.request("resources/read", serde_json::json!({ "uri": "boxengine://capability/gameplay.nav" }));
    assert_eq!(via_template["result"]["contents"][0]["mimeType"], "application/json");
    assert!(via_template["result"]["contents"][0]["text"].as_str().unwrap().contains("\"found\": true"));

    // 7. prompts
    let prompts = session.request("prompts/list", serde_json::json!({}));
    assert_eq!(prompts["result"]["prompts"].as_array().unwrap().len(), 5);
    let rendered = session.request("prompts/get", serde_json::json!({
        "name": "build-game",
        "arguments": { "goal": "第三人称收集游戏" }
    }));
    assert!(rendered["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("第三人称收集游戏"));

    // 8. 坏 JSON 与未知方法：错误码正确，会话继续可用
    session.send_raw("{not json");
    let parse_error: serde_json::Value = serde_json::from_str(&session.read_line()).unwrap();
    assert_eq!(parse_error["error"]["code"], -32700);
    let unknown = session.request("bogus/method", serde_json::json!({}));
    assert_eq!(unknown["error"]["code"], -32601);
    let still = session.request("ping", serde_json::json!({}));
    assert_eq!(still["result"], serde_json::json!({}));

    session.close();
}

#[test]
fn once_and_tools_cli_modes() {
    // --tools：逐行工具名
    let output = Command::new(env!("CARGO_BIN_EXE_boxengine-mcp"))
        .arg("--tools")
        .env("BOXENGINE_ROOT", repo_root())
        .output()
        .unwrap();
    assert!(output.status.success());
    let names: Vec<String> = String::from_utf8(output.stdout).unwrap().lines().map(str::to_string).collect();
    assert_eq!(names.len(), 15);
    assert!(names.contains(&"game_recipe".to_string()) && names.contains(&"self_check".to_string()));

    // --once <tool>：只打印那一个结果
    let output = Command::new(env!("CARGO_BIN_EXE_boxengine-mcp"))
        .args(["--once", "self_check"])
        .env("BOXENGINE_ROOT", repo_root())
        .output()
        .unwrap();
    assert!(output.status.success());
    let check: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(check["ok"], true);
    assert_eq!(check["data"]["source"], "live");

    // --once 未知工具：退出码 1，诊断走 stderr，stdout 保持干净
    let output = Command::new(env!("CARGO_BIN_EXE_boxengine-mcp"))
        .args(["--once", "no_such_tool"])
        .env("BOXENGINE_ROOT", repo_root())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty(), "stdout 只允许出现 JSON 结果");
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown tool"));

    // 缺参数：退出码 2
    let output = Command::new(env!("CARGO_BIN_EXE_boxengine-mcp")).arg("--once").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn works_without_a_repo_checkout() {
    // 把 exe 拷到仓库之外、仓库根也指向空目录：三个定位途径都失效，
    // 服务必须退回编译期内嵌快照，并如实说明（root = null, source = embedded）。
    let outside = std::env::temp_dir().join(format!("boxengine-mcp-detached-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let exe = outside.join(if cfg!(windows) { "boxengine-mcp.exe" } else { "boxengine-mcp" });
    std::fs::copy(env!("CARGO_BIN_EXE_boxengine-mcp"), &exe).unwrap();
    let empty = outside.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let output = Command::new(&exe)
        .args(["--once", "self_check"])
        .env("BOXENGINE_ROOT", &empty)
        .current_dir(&empty)
        .output()
        .unwrap();
    assert!(output.status.success());
    let check: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(check["data"]["source"], "embedded");
    assert_eq!(check["freshness"]["source"], "embedded");
    assert!(check["data"]["repo_root"].is_null(), "仓库根应定位不到");
    // 内嵌快照里能力矩阵的规模与仓库一致（同一份生成文件）。
    assert!(check["data"]["capability_matrix"]["entries"].as_u64().unwrap() >= 118);
    assert!(
        check["data"]["api_surface"]["wasmMembers"]
            .as_u64()
            .is_some_and(|members| members >= 329)
    );
    std::fs::remove_dir_all(&outside).ok();
}