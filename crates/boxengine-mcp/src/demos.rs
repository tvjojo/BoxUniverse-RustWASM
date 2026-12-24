//! demo 清单检索。清单由 `tools/build-demo-manifest.mjs` 生成，真实性徽章是它的权威；
//! 本模块只检索，并把"非 real 不能当证据"这句话随结果一起返回。

use crate::repo::{Repo, Source};
use serde_json::{json, Value};

/// 徽章含义（与 README「真实性徽章」一致）。
pub fn legend() -> Value {
    json!({
        "real": "有自动化测试证据，可以作为参考实现",
        "partial": "部分能力有证据，部分是 UI 模拟或基础渲染",
        "canvas2d": "Canvas2D 引擎，不是 WebGL/WASM 渲染",
        "broken": "已损坏，不要参考",
        "ui-mock": "界面模拟，不代表引擎能力",
        "legacy": "历史遗留路径",
    })
}

pub fn search(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let needle = args["query"].as_str().unwrap_or("").trim().to_lowercase();
    let status = args["status"].as_str().filter(|s| !s.is_empty());
    let renderer = args["renderer"].as_str().filter(|s| !s.is_empty());
    let limit = args["limit"].as_u64().unwrap_or(30).clamp(1, 200) as usize;

    let mut matched: Vec<&Value> = repo.manifest["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|page| {
            if let Some(status) = status {
                if page["status"] != status {
                    return false;
                }
            }
            if let Some(renderer) = renderer {
                if page["renderer"] != renderer {
                    return false;
                }
            }
            needle.is_empty()
                || page["path"].as_str().unwrap_or("").to_lowercase().contains(&needle)
                || page["evidence"].as_str().unwrap_or("").to_lowercase().contains(&needle)
        })
        .collect();
    matched.sort_by_key(|page| {
        let rank = if page["status"] == "real" { 0 } else { 1 };
        (rank, page["path"].as_str().unwrap_or("").to_string())
    });
    let returned: Vec<Value> = matched
        .iter()
        .take(limit)
        .map(|page| {
            json!({
                "path": page["path"],
                "status": page["status"],
                "renderer": page["renderer"],
                "kind": page["kind"],
                "evidence": page["evidence"],
                "url": format!("http://localhost:4173/{}（先 node tools/serve.mjs）", page["path"].as_str().unwrap_or("")),
            })
        })
        .collect();
    let non_real = returned.iter().filter(|p| p["status"] != "real").count();
    Ok(json!({
        "filters": { "query": needle, "status": status, "renderer": renderer },
        "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
        "totals": repo.manifest["totals"],
        "legend": legend(),
        "matched": matched.len(),
        "returned": returned.len(),
        "warning": if non_real > 0 { format!("返回里有 {non_real} 个不是 real：它们不能证明引擎能力，只当界面 / 写法参考。") } else { String::new() },
        "demos": returned,
    }))
}

/// 与一组联想词相关的 demo：只按**路径**匹配（证据说明对同类页面是同一句话，会全是噪声）。
pub fn related(repo: &Repo, tokens: &[String], limit: usize) -> Vec<Value> {
    let tokens: Vec<&String> = tokens.iter().filter(|t| t.len() >= 4).collect();
    let mut scored: Vec<(usize, &Value)> = repo.manifest["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|page| page["kind"] == "demo")
        .filter_map(|page| {
            let path = page["path"].as_str().unwrap_or("").to_lowercase().replace(['/', '-', '_', '.'], " ");
            let score = tokens.iter().filter(|token| path.contains(token.as_str())).count();
            (score > 0).then_some((score, page))
        })
        .collect();
    scored.sort_by_key(|(score, page)| (usize::MAX - *score, page["status"] != "real", page["path"].as_str().unwrap_or("").to_string()));
    scored
        .iter()
        .take(limit)
        .map(|(score, page)| {
            json!({ "path": page["path"], "status": page["status"], "renderer": page["renderer"], "relevance": score })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filters_by_status_and_renderer() {
        let repo = Repo::load();
        let real = search(&json!({"status": "real"})).unwrap();
        assert_eq!(real["matched"], repo.manifest["totals"]["real"]);
        assert!(real["demos"].as_array().unwrap().iter().all(|d| d["status"] == "real"));
        assert_eq!(real["warning"], "");

        let webgpu = search(&json!({"renderer": "wasm-webgpu", "limit": 200})).unwrap();
        assert_eq!(webgpu["matched"], 5);
        let shadows = search(&json!({"query": "shadows"})).unwrap();
        assert!(shadows["matched"].as_u64().unwrap() >= 3);
        // real 排在前面。
        let statuses: Vec<&str> = shadows["demos"].as_array().unwrap().iter().map(|d| d["status"].as_str().unwrap()).collect();
        let first_non_real = statuses.iter().position(|s| *s != "real");
        if let Some(index) = first_non_real {
            assert!(statuses[index..].iter().all(|s| *s != "real"));
        }
        assert_eq!(search(&json!({"query": "zzz-no-such-demo"})).unwrap()["matched"], 0);
    }

    #[test]
    fn non_real_results_carry_a_warning() {
        let partial = search(&json!({"status": "partial", "limit": 5})).unwrap();
        assert!(partial["warning"].as_str().unwrap().contains("5"));
    }

    #[test]
    fn related_ranks_relevant_real_demos_first() {
        let repo = Repo::load();
        let tokens = crate::capabilities::tokens("render.shadows", "Directional light shadows");
        let related = related(&repo, &tokens, 8);
        assert!(!related.is_empty());
        assert!(related.iter().all(|d| d["relevance"].as_u64().unwrap() > 0));
        // 相关性降序；分数相同时 real 在前。
        assert!(related.windows(2).all(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            let (ra, rb) = (a["relevance"].as_u64().unwrap(), b["relevance"].as_u64().unwrap());
            ra > rb || (ra == rb && (a["status"] == "real" || b["status"] != "real"))
        }), "{related:?}");
        let path_of = |d: &Value| d["path"].as_str().unwrap().to_string();
        assert!(related.iter().any(|d| path_of(d) == "examples/rust/shadows.html"), "{related:?}");
        assert!(related.iter().any(|d| path_of(d) == "examples/compat/shadows.html"), "{related:?}");
    }
}
