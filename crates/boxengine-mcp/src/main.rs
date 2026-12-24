//! boxengine-mcp 入口。
//!
//! - 无参数：MCP stdio 服务器（舰队标准形态：注册进 ZCode / `.mcp.json` 的 exe）。
//! - `--once <tool> [json 参数]`：单次直调（CI / 脚本 / 联调用，不经 JSON-RPC）。
//! - `--tools`：逐行打印工具名。
//!
//! stdout 只允许出现 JSON-RPC 消息：本文件里的诊断信息一律走 stderr。

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => boxengine_mcp::rpc::serve_stdio(),
        Some("--once") => {
            let Some(tool) = args.get(1) else {
                eprintln!("用法: boxengine-mcp --once <tool> '<json>'");
                std::process::exit(2);
            };
            let params: serde_json::Value = args
                .get(2)
                .map(|s| serde_json::from_str(s).unwrap_or_else(|e| panic!("参数 JSON 损坏: {e}")))
                .unwrap_or_else(|| serde_json::json!({}));
            match boxengine_mcp::call_tool(tool, &params) {
                Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("--tools") => {
            for tool in boxengine_mcp::tool_specs() {
                if let Some(name) = tool.get("name").and_then(|n| n.as_str()) {
                    println!("{name}");
                }
            }
        }
        Some(other) => {
            eprintln!("未知参数 {other}；用法：boxengine-mcp [stdio] | --once <tool> [json] | --tools");
            std::process::exit(2);
        }
    }
}
