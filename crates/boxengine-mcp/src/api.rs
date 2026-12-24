//! API 面检索。数据来自 `api-surface.json`（`tools/build-api-surface.mjs` 从源码生成）：
//! 这里只做查找与"真实调用点"扫描，签名与文档逐字来自源码，不手工维护第二份。

use crate::repo::{Repo, Source};
use serde_json::{json, Value};
use std::path::Path;

const SURFACES: &[(&str, &str)] = &[
    ("wasm", "核心 wasm 包 pkg/：BoxEngineWasm"),
    ("gameplay", "玩法包 gameplay-pkg/（RNG / 行为树 / 瓦片 / 2D 物理 / 导航）"),
    ("js", "JS façade 与 three.js 兼容层（js/src/index.ts、js/src/compat/index.ts 的导出）"),
    ("node", "Node SDK（@boxuniverse/boxengine/node）"),
    ("php", "PHP SDK（php/src）"),
];

/// API 面上的一个可调用符号（索引项；`hit` / `to_value` 决定对外的形状）。
pub struct Symbol {
    surface: &'static str,
    owner: Option<String>,
    name: String,
    js_name: String,
    kind: String,
    signature: String,
    js_call: String,
    doc: String,
    file: String,
    line: u64,
    detail: Value,
}

fn param_list(params: &Value) -> String {
    params
        .as_array()
        .map(|list| {
            list.iter()
                .map(|p| match (p["name"].as_str(), p["type"].as_str().filter(|t| !t.is_empty())) {
                    (Some(name), Some(ty)) => format!("{name}: {ty}"),
                    (Some(name), None) => name.to_string(),
                    _ => String::new(),
                })
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn arg_list(params: &Value) -> String {
    params
        .as_array()
        .map(|list| list.iter().filter_map(|p| p["name"].as_str()).collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}

fn rust_symbols(repo: &Repo, surface: &'static str) -> Vec<Symbol> {
    let data = &repo.api["surfaces"][surface];
    let instance = if surface == "wasm" { "engine" } else { "obj" };
    let mut symbols = Vec::new();
    for ty in data["types"].as_array().into_iter().flatten() {
        let owner = ty["name"].as_str().unwrap_or("").to_string();
        for member in ty["members"].as_array().into_iter().flatten() {
            let name = member["name"].as_str().unwrap_or("").to_string();
            let js_name = member["jsName"].as_str().unwrap_or(&name).to_string();
            let kind = member["kind"].as_str().unwrap_or("method").to_string();
            let args = arg_list(&member["params"]);
            let js_call = match kind.as_str() {
                "constructor" => format!("new {owner}({args})"),
                "static" => format!("{owner}.{js_name}({args})"),
                _ => format!("{instance}.{js_name}({args})"),
            };
            let mut signature = format!("fn {name}({})", param_list(&member["params"]));
            if let Some(returns) = member["returns"].as_str().filter(|r| !r.is_empty()) {
                signature.push_str(&format!(" -> {returns}"));
            }
            symbols.push(Symbol {
                surface,
                owner: Some(owner.clone()),
                name,
                js_name,
                kind,
                signature,
                js_call,
                doc: member["doc"].as_str().unwrap_or("").to_string(),
                file: member["file"].as_str().unwrap_or("").to_string(),
                line: member["line"].as_u64().unwrap_or(0),
                detail: member.clone(),
            });
        }
    }
    for function in data["functions"].as_array().into_iter().flatten() {
        let name = function["name"].as_str().unwrap_or("").to_string();
        let mut signature = format!("fn {name}({})", param_list(&function["params"]));
        if let Some(returns) = function["returns"].as_str().filter(|r| !r.is_empty()) {
            signature.push_str(&format!(" -> {returns}"));
        }
        symbols.push(Symbol {
            surface,
            owner: None,
            js_call: format!("{name}({})", arg_list(&function["params"])),
            name,
            js_name: function["jsName"].as_str().unwrap_or("").to_string(),
            kind: "function".to_string(),
            signature,
            doc: function["doc"].as_str().unwrap_or("").to_string(),
            file: function["file"].as_str().unwrap_or("").to_string(),
            line: function["line"].as_u64().unwrap_or(0),
            detail: function.clone(),
        });
    }
    symbols
}

fn script_symbols(repo: &Repo) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    for export in repo.api["surfaces"]["js"].as_array().into_iter().flatten() {
        let name = export["name"].as_str().unwrap_or("").to_string();
        let kind = format!("js-{}", export["kind"].as_str().unwrap_or("value"));
        let exported_as = export["exportedAs"].as_str().unwrap_or(&name);
        symbols.push(Symbol {
            surface: "js",
            owner: export["file"].as_str().map(str::to_string),
            signature: format!("export {{ {exported_as} }} from '{}'", export["from"].as_str().unwrap_or("")),
            js_call: format!("import {{ {} }} from '@boxuniverse/boxengine'", name),
            name,
            js_name: String::new(),
            kind,
            doc: String::new(),
            file: export["file"].as_str().unwrap_or("").to_string(),
            line: 0,
            detail: export.clone(),
        });
    }
    for declaration in repo.api["surfaces"]["node"].as_array().into_iter().flatten() {
        let name = declaration["name"].as_str().unwrap_or("").to_string();
        let kind = declaration["kind"].as_str().unwrap_or("declaration").to_string();
        symbols.push(Symbol {
            surface: "node",
            owner: declaration["file"].as_str().map(str::to_string),
            signature: declaration["signature"].as_str().unwrap_or("").to_string(),
            js_call: format!("import {{ {name} }} from '@boxuniverse/boxengine/node'"),
            name,
            js_name: String::new(),
            kind,
            doc: declaration["doc"].as_str().unwrap_or("").to_string(),
            file: declaration["file"].as_str().unwrap_or("").to_string(),
            line: declaration["line"].as_u64().unwrap_or(0),
            detail: declaration.clone(),
        });
    }
    for method in repo.api["surfaces"]["php"].as_array().into_iter().flatten() {
        let class = method["class"].as_str().unwrap_or("");
        let name = method["name"].as_str().unwrap_or("").to_string();
        let params = method["params"].as_array().map(|list| list.iter().filter_map(|p| p.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let mut signature = format!("public function {name}({params})");
        if let Some(returns) = method["returns"].as_str().filter(|r| !r.is_empty()) {
            signature.push_str(&format!(": {returns}"));
        }
        symbols.push(Symbol {
            surface: "php",
            owner: Some(class.to_string()),
            signature,
            js_call: if name == "__construct" { format!("new {class}({params})") } else { format!("->{name}(…)") },
            name,
            js_name: String::new(),
            kind: method["kind"].as_str().unwrap_or("method").to_string(),
            doc: method["doc"].as_str().unwrap_or("").to_string(),
            file: method["file"].as_str().unwrap_or("").to_string(),
            line: method["line"].as_u64().unwrap_or(0),
            detail: method.clone(),
        });
    }
    symbols
}

fn index(repo: &Repo) -> Vec<Symbol> {
    let mut symbols = rust_symbols(repo, "wasm");
    symbols.extend(rust_symbols(repo, "gameplay"));
    symbols.extend(script_symbols(repo));
    symbols
}

impl Symbol {
    /// 是否就是 `(surface, owner, name)` 指向的那个符号；owner 留空 = 不限所属类型。
    pub fn matches(&self, surface: &str, owner: &str, name: &str) -> bool {
        self.surface == surface
            && self.name.eq_ignore_ascii_case(name)
            && (owner.is_empty() || self.owner.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(owner)))
    }

    pub fn to_value(&self) -> Value {
        hit(self)
    }
}

/// 整个 API 面（供配方与测试做存在性核对）。
pub fn all_symbols(repo: &Repo) -> Vec<Symbol> {
    index(repo)
}

fn squash(text: &str) -> String {
    text.to_lowercase().replace('_', "")
}

/// 0 = 名字完全相同，1 = 名字开头，2 = 名字包含，3 = 文档里有。
fn rank(symbol: &Symbol, needle: &str) -> Option<usize> {
    let name = symbol.name.to_lowercase();
    if name == needle {
        return Some(0);
    }
    let squashed = squash(&name);
    let needle_squashed = squash(needle);
    if name.starts_with(needle) || squashed.starts_with(&needle_squashed) {
        return Some(1);
    }
    if name.contains(needle) || squashed.contains(&needle_squashed) {
        return Some(2);
    }
    if needle.len() >= 4 && symbol.doc.to_lowercase().contains(needle) {
        return Some(3);
    }
    None
}

fn hit(symbol: &Symbol) -> Value {
    let doc: String = symbol.doc.chars().take(320).collect();
    json!({
        "surface": symbol.surface,
        "owner": symbol.owner,
        "name": symbol.name,
        "jsName": if symbol.js_name.is_empty() { Value::Null } else { json!(symbol.js_name) },
        "kind": symbol.kind,
        "signature": symbol.signature,
        "jsCall": symbol.js_call,
        "doc": doc,
        "file": symbol.file,
        "line": symbol.line,
    })
}

pub fn surfaces() -> Value {
    json!(SURFACES.iter().map(|(id, what)| json!({ "id": id, "what": what })).collect::<Vec<_>>())
}

pub fn search(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let needle = args["query"].as_str().unwrap_or("").trim().to_lowercase();
    if needle.is_empty() {
        return Err("缺少 query（符号名关键字）".into());
    }
    let surface = args["surface"].as_str().filter(|s| *s != "all").filter(|s| !s.is_empty());
    let limit = args["limit"].as_u64().unwrap_or(25).clamp(1, 100) as usize;
    let all = index(&repo);
    let mut hits: Vec<(usize, &Symbol)> = all
        .iter()
        .filter(|symbol| surface.is_none_or(|s| symbol.surface == s))
        .filter_map(|symbol| rank(symbol, &needle).map(|rank| (rank, symbol)))
        .collect();
    // 稳定排序：同名时保持 wasm → gameplay → js → node → php 的源码顺序。
    hits.sort_by_key(|(rank, symbol)| (*rank, symbol.surface, symbol.name.clone()));
    let returned: Vec<Value> = hits.iter().take(limit).map(|(_, symbol)| hit(symbol)).collect();
    Ok(json!({
        "query": needle,
        "surfaces": surfaces(),
        "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
        "matched": hits.len(),
        "returned": returned.len(),
        "note": "签名与文档逐字取自源码；是否经过测试验证请用 capabilities_query 交叉确认。",
        "symbols": returned,
        "next": "api_get {symbol} 取完整参数与真实调用点。",
    }))
}

/// 与一组联想词相关的 wasm / gameplay 成员（按方法名匹配）。
pub fn related(repo: &Repo, tokens: &[String], limit: usize) -> Vec<Value> {
    let tokens: Vec<&String> = tokens.iter().filter(|t| t.len() >= 4).collect();
    let all = index(repo);
    let mut scored: Vec<(usize, &Symbol)> = all
        .iter()
        .filter(|symbol| matches!(symbol.surface, "wasm" | "gameplay"))
        .filter_map(|symbol| {
            let name = symbol.name.to_lowercase().replace('_', " ");
            let score = tokens.iter().filter(|token| name.contains(token.as_str())).count();
            (score > 0).then_some((score, symbol))
        })
        .collect();
    scored.sort_by_key(|(score, symbol)| (usize::MAX - *score, symbol.surface, symbol.name.clone()));
    scored
        .iter()
        .take(limit)
        .map(|(score, symbol)| {
            let mut item = hit(symbol);
            item["relevance"] = json!(score);
            item
        })
        .collect()
}

pub fn get(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let symbol_name = args["symbol"].as_str().unwrap_or("").trim().to_lowercase();
    if symbol_name.is_empty() {
        return Err("缺少 symbol（符号名）".into());
    }
    let surface = args["surface"].as_str().filter(|s| *s != "all").filter(|s| !s.is_empty());
    let owner = args["owner"].as_str().filter(|s| !s.is_empty()).map(str::to_lowercase);
    let want_usages = args["usages"].as_bool().unwrap_or(true);
    let all = index(&repo);
    let matches: Vec<&Symbol> = all
        .iter()
        .filter(|symbol| surface.is_none_or(|s| symbol.surface == s))
        .filter(|symbol| symbol.name.to_lowercase() == symbol_name || symbol.js_name.to_lowercase() == symbol_name)
        .filter(|symbol| owner.as_ref().is_none_or(|o| symbol.owner.as_deref().is_some_and(|owner| owner.to_lowercase() == *o)))
        .collect();
    if matches.is_empty() {
        let mut near: Vec<(usize, &Symbol)> = all
            .iter()
            .filter(|symbol| surface.is_none_or(|s| symbol.surface == s))
            .filter_map(|symbol| rank(symbol, &symbol_name).map(|rank| (rank, symbol)))
            .collect();
        near.sort_by_key(|(rank, symbol)| (*rank, symbol.name.clone()));
        return Ok(json!({
            "found": false,
            "error": format!("没有符号 {symbol_name:?}"),
            "did_you_mean": near.iter().take(8).map(|(_, symbol)| symbol.name.clone()).collect::<Vec<_>>(),
            "next": "api_search {query} 模糊搜；下划线不敏感。",
        }));
    }
    let mut usages_cache: Option<Option<Vec<Value>>> = None;
    let symbols: Vec<Value> = matches
        .iter()
        .map(|symbol| {
            let mut detail = symbol.detail.clone();
            if let Some(object) = detail.as_object_mut() {
                object.insert("surface".into(), json!(symbol.surface));
                object.insert("owner".into(), json!(symbol.owner));
                object.insert("jsCall".into(), json!(symbol.js_call));
                object.insert("signature".into(), json!(symbol.signature));
            }
            if want_usages {
                // 同名符号共用一份调用点扫描。
                let usages = usages_cache.get_or_insert_with(|| find_usages(&repo, &matches[0].name));
                detail["usages"] = match usages {
                    Some(list) if list.is_empty() => json!({ "count": 0, "note": "仓库里没有直接调用点（可能是内部 / 新加的 API）" }),
                    Some(list) => json!({ "count": list.len(), "sites": list }),
                    None => json!("需要 live 仓库才能扫描调用点"),
                };
            }
            detail
        })
        .collect();
    Ok(json!({
        "found": true,
        "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
        "count": symbols.len(),
        "symbols": symbols,
    }))
}

/// 仓库里的真实调用点：demo / e2e / 单测里 `name(` 出现的行（每个文件取第一处）。
/// 不在仓库内时返回 `None`。
fn find_usages(repo: &Repo, name: &str) -> Option<Vec<Value>> {
    let root = repo.root.as_ref()?;
    let needle = format!("{name}(");
    let mut sites = Vec::new();
    for dir in ["examples", "js/e2e", "js/tests", "js/src", "php/tests", "php/examples"] {
        let mut files = Vec::new();
        walk_files(&root.join(dir), &["html", "js", "ts", "php"], &mut files);
        files.sort();
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let relative = file.strip_prefix(root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
            for (index, line) in text.lines().enumerate() {
                if line.contains(&needle) {
                    let code: String = line.trim().chars().take(180).collect();
                    sites.push(json!({ "file": relative, "line": index + 1, "code": code }));
                    break;
                }
            }
            if sites.len() >= 8 {
                return Some(sites);
            }
        }
    }
    Some(sites)
}

fn walk_files(dir: &Path, extensions: &[&str], out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with('.') && name != "node_modules" && !name.ends_with("pkg") && name != "dist" {
                walk_files(&path, extensions, out);
            }
        } else if path.extension().is_some_and(|ext| extensions.iter().any(|e| *e == ext)) {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_covers_the_generated_surface() {
        let repo = Repo::load();
        let symbols = index(&repo);
        let totals = &repo.api["totals"];
        let expected = totals["wasmMembers"].as_u64().unwrap()
            + totals["wasmFunctions"].as_u64().unwrap()
            + totals["gameplayMembers"].as_u64().unwrap()
            + totals["gameplayFunctions"].as_u64().unwrap()
            + totals["jsExports"].as_u64().unwrap()
            + totals["nodeDeclarations"].as_u64().unwrap()
            + totals["phpMethods"].as_u64().unwrap();
        assert_eq!(symbols.len() as u64, expected);
    }

    #[test]
    fn search_is_underscore_insensitive_and_ranks_exact_first() {
        let shadows = search(&json!({"query": "set_shadow_cascades"})).unwrap();
        assert_eq!(shadows["symbols"][0]["name"], "set_shadow_cascades");
        assert_eq!(shadows["symbols"][0]["owner"], "BoxEngineWasm");
        assert_eq!(shadows["symbols"][0]["file"], "crates/boxengine-wasm/src/lib.rs");
        assert_eq!(shadows["symbols"][0]["jsCall"], "engine.set_shadow_cascades(count)");

        // 下划线不敏感：shadowcascade 命中 shadow_cascades（开头匹配，排第一），也命中 set_shadow_cascades。
        let squashed = search(&json!({"query": "shadowcascade"})).unwrap();
        assert_eq!(squashed["symbols"][0]["name"], "shadow_cascades");
        let names: Vec<&str> = squashed["symbols"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"set_shadow_cascades"), "{names:?}");

        let gameplay = search(&json!({"query": "find_path", "surface": "gameplay"})).unwrap();
        assert!(gameplay["symbols"].as_array().unwrap().iter().all(|s| s["surface"] == "gameplay"));
        assert!(gameplay["symbols"].as_array().unwrap().iter().any(|s| s["owner"] == "NavGrid"));

        let php = search(&json!({"query": "addBox", "surface": "php"})).unwrap();
        assert_eq!(php["symbols"][0]["signature"], "public function addBox(string $id, array $params, array $options = []): self");

        assert!(search(&json!({"query": "  "})).is_err());
        assert_eq!(search(&json!({"query": "zzz_no_such_symbol"})).unwrap()["matched"], 0);
    }

    #[test]
    fn get_returns_full_detail_with_real_call_sites_or_suggestions() {
        let result = get(&json!({"symbol": "set_position"})).unwrap();
        assert_eq!(result["found"], true);
        let symbol = &result["symbols"][0];
        assert_eq!(symbol["params"].as_array().unwrap().len(), 4);
        assert_eq!(symbol["params"][1]["type"], "f32");
        assert!(symbol["usages"]["count"].as_u64().unwrap() > 0, "live 仓库里应有调用点");
        assert!(symbol["usages"]["sites"][0]["file"].as_str().unwrap().starts_with("examples/"));

        let constructor = get(&json!({"symbol": "new", "owner": "NavGrid"})).unwrap();
        assert_eq!(constructor["symbols"][0]["jsCall"], "new NavGrid(width, height)");
        assert_eq!(get(&json!({"symbol": "new"})).unwrap()["count"].as_u64().unwrap() > 1, true);

        let none = get(&json!({"symbol": "no_such_symbol"})).unwrap();
        assert_eq!(none["found"], false);
        assert!(get(&json!({"symbol": "renderPage"})).unwrap()["count"].as_u64().unwrap() >= 2, "JS 与 Node 都导出");
        assert!(get(&json!({})).is_err());
        // 关掉调用点扫描就不带 usages。
        let quiet = get(&json!({"symbol": "set_position", "usages": false})).unwrap();
        assert!(quiet["symbols"][0].get("usages").is_none());
    }

    #[test]
    fn related_api_matches_method_names() {
        let repo = Repo::load();
        let tokens = crate::capabilities::tokens("render.shadows", "Directional light shadows");
        let related = related(&repo, &tokens, 10);
        assert!(!related.is_empty());
        assert!(related.iter().all(|s| s["relevance"].as_u64().unwrap() > 0));
        assert!(related.iter().any(|s| s["name"].as_str().unwrap().contains("shadow")));
    }
}
