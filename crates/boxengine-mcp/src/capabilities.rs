//! 能力矩阵查询、单能力详情、已知边界（README「尚未实现」）。
//!
//! 状态不是这里算出来的：矩阵由 `tools/build-capability-matrix.mjs` 按仓库里测试文件是否
//! 存在推导。本模块只做检索与"相关项"联想，并且在 live 时**重新核对**证据文件是否还在。

use crate::repo::{Repo, Source};
use crate::{api, demos};
use serde_json::{json, Value};

/// 太泛、不拿来联想的词。
const STOPWORDS: &[&str] = &[
    "with", "from", "into", "that", "this", "test", "tests", "tested", "engine", "render", "scene",
    "three", "binding", "bindings", "support", "supported", "using", "used", "based", "data",
];

pub fn area_of(id: &str) -> &str {
    id.split('.').next().unwrap_or(id)
}

/// 按领域（id 首段）汇总 real / partial / none。
pub fn area_totals(matrix: &Value) -> Vec<Value> {
    let mut areas: std::collections::BTreeMap<String, (u64, u64, u64)> = Default::default();
    for capability in matrix["capabilities"].as_array().into_iter().flatten() {
        let Some(id) = capability["id"].as_str() else { continue };
        let entry = areas.entry(area_of(id).to_string()).or_default();
        match capability["status"].as_str() {
            Some("partial") => entry.1 += 1,
            Some("real") => entry.0 += 1,
            _ => entry.2 += 1,
        }
    }
    areas
        .into_iter()
        .map(|(area, (real, partial, none))| {
            json!({ "area": area, "real": real, "partial": partial, "none": none, "total": real + partial + none })
        })
        .collect()
}

fn source_name(repo: &Repo) -> &'static str {
    match repo.source() {
        Source::Live => "live",
        Source::Embedded => "embedded",
    }
}

fn status_meaning() -> Value {
    json!({
        "real": "至少有一个自动化测试（单测或 e2e）作为证据，且证据文件在仓库里真实存在",
        "partial": "只有源码或 demo 证据，没有自动化测试 —— 可以试，但不要当成已验证",
        "none": "没有任何证据 —— 不要使用",
    })
}

/// 带上 live 复核的证据：文件是否还在、哪些引用缺失。
fn evidence(repo: &Repo, capability: &Value) -> (Vec<Value>, Vec<String>) {
    let mut items = Vec::new();
    let mut missing = Vec::new();
    for item in capability["evidence"].as_array().into_iter().flatten() {
        let reference = item["ref"].as_str().unwrap_or("");
        let exists = repo.evidence_exists(reference, item["exists"].as_bool());
        if !exists {
            missing.push(reference.to_string());
        }
        items.push(json!({ "type": item["type"], "ref": reference, "exists": exists }));
    }
    (items, missing)
}

pub fn query(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let needle = args["query"].as_str().unwrap_or("").trim().to_lowercase();
    let status = args["status"].as_str().filter(|s| !s.is_empty());
    let area = args["area"].as_str().filter(|s| !s.is_empty());
    let limit = args["limit"].as_u64().unwrap_or(40).clamp(1, 200) as usize;

    let mut matched: Vec<&Value> = repo.matrix["capabilities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|capability| {
            if let Some(status) = status {
                if capability["status"] != status {
                    return false;
                }
            }
            if let Some(area) = area {
                if area_of(capability["id"].as_str().unwrap_or("")) != area {
                    return false;
                }
            }
            needle.is_empty()
                || capability["id"].as_str().unwrap_or("").to_lowercase().contains(&needle)
                || capability["title"].as_str().unwrap_or("").to_lowercase().contains(&needle)
        })
        .collect();
    matched.sort_by_key(|capability| {
        // real 在前，然后按 id 稳定排序。
        let rank = match capability["status"].as_str() {
            Some("real") => 0,
            Some("partial") => 1,
            _ => 2,
        };
        (rank, capability["id"].as_str().unwrap_or("").to_string())
    });
    let mut missing_evidence = Vec::new();
    let returned: Vec<Value> = matched
        .iter()
        .take(limit)
        .map(|capability| {
            let (items, missing) = evidence(&repo, capability);
            missing_evidence.extend(missing.iter().cloned());
            json!({
                "id": capability["id"],
                "title": capability["title"],
                "status": capability["status"],
                "evidence": items,
            })
        })
        .collect();
    Ok(json!({
        "filters": { "query": needle, "status": status, "area": area },
        "source": source_name(&repo),
        "totals": repo.matrix["totals"],
        "areas": if needle.is_empty() && status.is_none() && area.is_none() { Some(area_totals(&repo.matrix)) } else { None },
        "matched": matched.len(),
        "returned": returned.len(),
        "status_meaning": status_meaning(),
        "missing_evidence_refs": missing_evidence,
        "capabilities": returned,
        "next": "capability_get {id} 看证据与相关 demo / API / 边界；boundaries 看不能依赖什么。",
    }))
}

pub fn get(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let id = args["id"].as_str().unwrap_or("").trim();
    if id.is_empty() {
        return Err("缺少 id（能力 id，如 render.shadows）".into());
    }
    let capabilities = repo.matrix["capabilities"].as_array().cloned().unwrap_or_default();
    let Some(capability) = capabilities.iter().find(|c| c["id"] == id) else {
        // 没有完全相同的 id：按"整串包含 → 任一片段包含"给相近的 id。
        let needle = id.to_lowercase();
        let parts: Vec<String> = needle
            .split(['.', '-', '_', '/'])
            .filter(|part| part.len() >= 3)
            .map(str::to_string)
            .collect();
        let closeness = |candidate: &str| -> Option<usize> {
            let candidate = candidate.to_lowercase();
            if candidate.contains(&needle) {
                return Some(0);
            }
            // 片段子串命中排在前面；拼错（编辑距离 ≤ 2）的排在后面。
            parts.iter().enumerate().find_map(|(index, part)| candidate.contains(part).then_some(index + 1)).or_else(|| {
                parts.iter().enumerate().find_map(|(index, part)| {
                    (part.len() >= 4 && candidate.split(['.', '-', '_', '/']).any(|segment| edit_distance(part, segment) <= 2))
                        .then_some(10 + index)
                })
            })
        };
        let mut near: Vec<(usize, String)> = capabilities
            .iter()
            .filter_map(|c| closeness(c["id"].as_str().unwrap_or("")).map(|rank| (rank, c["id"].as_str().unwrap_or("").to_string())))
            .collect();
        near.sort();
        near.truncate(8);
        return Ok(json!({
            "found": false,
            "error": format!("没有能力 {id:?}"),
            "did_you_mean": near.iter().map(|(_, id)| id).collect::<Vec<_>>(),
            "next": "capabilities_query {query:\"…\"} 按关键字搜；不带参数看全部领域。",
        }));
    };
    let (items, missing) = evidence(&repo, capability);
    let tokens = tokens(id, capability["title"].as_str().unwrap_or(""));
    let related_demos = demos::related(&repo, &tokens, 8);
    let related_api = api::related(&repo, &tokens, 10);
    let boundary_list = read_boundaries(&repo.readme());
    let related_boundaries: Vec<Value> = boundary_list
        .iter()
        .filter(|boundary| tokens.iter().any(|token| boundary.matches(token)))
        .take(8)
        .map(|boundary| boundary.to_json())
        .collect();
    Ok(json!({
        "found": true,
        "capability": {
            "id": capability["id"],
            "title": capability["title"],
            "status": capability["status"],
            "status_meaning": status_meaning()[capability["status"].as_str().unwrap_or("")],
            "evidence": items,
            "missing_evidence_refs": missing,
        },
        "related_demos": related_demos,
        "related_api": related_api,
        "related_boundaries": related_boundaries,
        "source": source_name(&repo),
        "next": "api_get {symbol} 拿签名与真实调用点；demo_search {query} 找页面；boundaries 看边界。",
    }))
}

/// 字符编辑距离（Levenshtein），用来把拼错的能力 id 对回真的 id。
fn edit_distance(a: &str, b: &str) -> usize {
    let target: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=target.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in target.iter().enumerate() {
            let substitute = previous[j] + usize::from(ca != *cb);
            current.push(substitute.min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[target.len()]
}

/// 从能力 id 与标题提取联想词：id 的各段 + 标题里 ≥ 5 字母的英文单词。
pub fn tokens(id: &str, title: &str) -> Vec<String> {
    let mut tokens: Vec<String> = id
        .split(['.', '-', '_', '/'])
        .filter(|part| part.len() >= 4)
        .map(str::to_lowercase)
        .collect();
    tokens.extend(
        title
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| word.len() >= 5 && !STOPWORDS.contains(&word.to_lowercase().as_str()))
            .map(|word| word.to_lowercase()),
    );
    tokens.sort();
    tokens.dedup();
    tokens
}

pub struct Boundary {
    /// `missing` = ❌ 完全没有；`boundary` = ⚠️ 有，但有不支持的情况。
    pub level: &'static str,
    pub title: String,
    pub text: String,
}

impl Boundary {
    fn matches(&self, token: &str) -> bool {
        self.text.to_lowercase().contains(token)
    }

    fn to_json(&self) -> Value {
        json!({ "level": self.level, "title": self.title, "text": self.text })
    }
}

/// 解析 README 的「尚未实现」小节：每个顶层 `- ` 列表项一条。
pub fn read_boundaries(readme: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();
    let mut in_section = false;
    let mut current: Option<Boundary> = None;
    for line in readme.lines() {
        if line.starts_with("## ") {
            // 遇到下一个二级标题：小节结束。
            if in_section {
                break;
            }
            in_section = line.contains("尚未实现");
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some(rest) = line.strip_prefix("- ") {
            if let Some(done) = current.take() {
                boundaries.push(done);
            }
            let level = if rest.contains('❌') { "missing" } else { "boundary" };
            current = Some(Boundary { level, title: bullet_title(rest), text: rest.trim().to_string() });
        } else if let Some(boundary) = current.as_mut() {
            if line.starts_with("  ") {
                // 缩进的续行并回同一条。
                boundary.text.push(' ');
                boundary.text.push_str(line.trim());
            }
        }
    }
    if let Some(done) = current.take() {
        boundaries.push(done);
    }
    boundaries
}

/// 列表项的短标题：优先取第一对 `**粗体**`，否则取到第一个冒号为止。
fn bullet_title(text: &str) -> String {
    if let Some(start) = text.find("**") {
        if let Some(end) = text[start + 2..].find("**").map(|offset| offset + start + 2) {
            if end > start + 2 {
                return text[start + 2..end].trim().to_string();
            }
        }
    }
    let head = text.split(['：', ':']).next().unwrap_or(text).trim();
    head.chars().take(60).collect()
}


pub fn boundaries(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let needle = args["query"].as_str().unwrap_or("").trim().to_lowercase();
    let limit = args["limit"].as_u64().unwrap_or(40).clamp(1, 100) as usize;
    let all = read_boundaries(&repo.readme());
    let matched: Vec<&Boundary> = all
        .iter()
        .filter(|boundary| needle.is_empty() || boundary.text.to_lowercase().contains(&needle))
        .collect();
    let missing = matched.iter().filter(|b| b.level == "missing").count();
    Ok(json!({
        "rule": "这里列出的都不要当成可用能力；需要时先 capabilities_query 确认有没有 real 的替代。",
        "source": source_name(&repo),
        "total": all.len(),
        "matched": matched.len(),
        "returned": matched.len().min(limit),
        "levels": { "missing": missing, "boundary": matched.len() - missing },
        "items": matched.iter().take(limit).map(|boundary| boundary.to_json()).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix_count(repo: &Repo, status: &str) -> u64 {
        repo.matrix["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["status"] == status)
            .count() as u64
    }

    #[test]
    fn query_matches_the_matrix() {
        let repo = Repo::load();
        let total = repo.matrix["capabilities"].as_array().unwrap().len() as u64;
        let all = query(&json!({})).unwrap();
        assert_eq!(all["matched"], total);
        assert_eq!(all["returned"], 40.min(total as usize) as u64);
        assert!(all["areas"].is_array(), "不带筛选时给出领域统计");

        let render = query(&json!({"area": "render"})).unwrap();
        assert!(render["matched"].as_u64().unwrap() > 40);
        assert!(render["areas"].is_null());
        assert!(render["capabilities"].as_array().unwrap().iter().all(|c| c["id"].as_str().unwrap().starts_with("render.")));

        let partial = query(&json!({"status": "partial"})).unwrap();
        assert_eq!(partial["matched"], matrix_count(&repo, "partial"));
        let search = query(&json!({"query": "shadow"})).unwrap();
        assert!(search["matched"].as_u64().unwrap() >= 5);
        assert!(search["capabilities"].as_array().unwrap().iter().all(|c| {
            let text = format!("{} {}", c["id"].as_str().unwrap(), c["title"].as_str().unwrap()).to_lowercase();
            text.contains("shadow")
        }));
        assert_eq!(query(&json!({"query": "zzz-no-such-thing"})).unwrap()["matched"], 0);
    }

    #[test]
    fn area_totals_sum_to_the_matrix() {
        let repo = Repo::load();
        let areas = area_totals(&repo.matrix);
        let sum: u64 = areas.iter().map(|a| a["total"].as_u64().unwrap()).sum();
        assert_eq!(sum, repo.matrix["capabilities"].as_array().unwrap().len() as u64);
        assert_eq!(repo.matrix["totals"]["real"], areas.iter().map(|a| a["real"].as_u64().unwrap()).sum::<u64>());
    }

    #[test]
    fn get_returns_evidence_and_relations_or_suggestions() {
        let shadows = get(&json!({"id": "render.shadows"})).unwrap();
        assert_eq!(shadows["found"], true);
        assert_eq!(shadows["capability"]["status"], "real");
        let evidence = shadows["capability"]["evidence"].as_array().unwrap();
        assert!(!evidence.is_empty());
        // 测试在仓库内运行：证据文件必须真实存在。
        assert!(evidence.iter().all(|e| e["exists"] == true), "{evidence:?}");
        assert!(!shadows["related_demos"].as_array().unwrap().is_empty());
        assert!(!shadows["related_api"].as_array().unwrap().is_empty());

        let missing = get(&json!({"id": "render.nope"})).unwrap();
        assert_eq!(missing["found"], false);
        // 片段命中也给建议：render.* 里的能力。
        let near = missing["did_you_mean"].as_array().unwrap();
        assert!(!near.is_empty() && near.len() <= 8);
        assert!(near.iter().all(|id| id.as_str().unwrap().starts_with("render.")), "{near:?}");
        assert!(get(&json!({})).is_err());
        assert!(get(&json!({"id": "  "})).is_err());
    }

    #[test]
    fn typo_in_a_capability_id_still_gets_suggestions() {
        let typo = get(&json!({"id": "physcis.charcter"})).unwrap();
        assert_eq!(typo["found"], false);
        let near: Vec<&str> = typo["did_you_mean"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(near.contains(&"physics.character"), "{near:?}");
        assert!(get(&json!({"id": "zzz.qqq"})).unwrap()["did_you_mean"].as_array().unwrap().is_empty());
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("physcis", "physics"), 2, "相邻两字母换位 = 两次替换");
    }

    #[test]
    fn known_limits_are_parsed_from_the_readme() {
        let all = boundaries(&json!({})).unwrap();
        assert!(all["total"].as_u64().unwrap() >= 20);
        assert!(all["levels"]["missing"].as_u64().unwrap() >= 3, "至少有 ❌ 项");
        let text = serde_json::to_string(&all).unwrap();
        assert!(text.contains("BoxUniverse 旧格式兼容"), "D9 决策必须在清单里");
        let filtered = boundaries(&json!({"query": "WebGPU"})).unwrap();
        assert!(filtered["matched"].as_u64().unwrap() >= 3);
        assert!(filtered["matched"].as_u64().unwrap() < all["total"].as_u64().unwrap());
        assert_eq!(boundaries(&json!({"query": "zzz-no-such-thing"})).unwrap()["matched"], 0);
    }

    #[test]
    fn bullet_titles_prefer_bold_text() {
        assert_eq!(bullet_title("⚠️ **glTF 加载（P2-A 完成）**：解析 + 解码"), "glTF 加载（P2-A 完成）");
        assert_eq!(bullet_title("❌ **纹理绑定**：`js/src/Material.ts`"), "纹理绑定");
        assert_eq!(bullet_title("没有粗体的条目：后面还有话"), "没有粗体的条目");
    }

    #[test]
    fn tokens_skip_noise() {
        let found = tokens("render.webgl2.texture", "Indexed draw, UVs, procedural texture sampling");
        // id 的各段都算（render 是领域名）；标题里只留 ≥ 5 字母且不是停用词的词。
        assert!(found.contains(&"texture".to_string()) && found.contains(&"webgl2".to_string()));
        assert!(found.iter().any(|t| t == "indexed") && found.iter().any(|t| t == "procedural"));
        let noisy = tokens("x.y", "Directional shadows with support from the tested engine");
        assert!(noisy.contains(&"directional".to_string()));
        assert!(!noisy.iter().any(|t| ["with", "support", "from", "tested", "engine"].contains(&t.as_str())), "{noisy:?}");
    }
}
