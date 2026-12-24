//! 仓库定位与数据装载：live 优先，内嵌兜底。
//!
//! 三个生成文件（能力矩阵 / demo 清单 / API 面）与 README、核心文档都在编译期内嵌，
//! 所以 exe 被拷到仓库之外也还能回答问题；只要能定位到仓库根，就改读磁盘上的最新文件。
//! 哪种生效由 `Repo::source` 如实上报，调用方（`self_check` / `repo_status`）不猜。

use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

pub const EMBEDDED_MATRIX: &str = include_str!("../../../capability-matrix.json");
pub const EMBEDDED_MANIFEST: &str = include_str!("../../../demo-manifest.json");
pub const EMBEDDED_API: &str = include_str!("../../../api-surface.json");
pub const EMBEDDED_README: &str = include_str!("../../../README.md");

/// 仓库相对路径 → 编译期内嵌的正文。ADR / Spike / 大篇计划只在 live 时可读。
const EMBEDDED_DOCS: &[(&str, &str)] = &[
    ("docs/CAPABILITIES.md", include_str!("../../../docs/CAPABILITIES.md")),
    ("docs/BOXSCENE.md", include_str!("../../../docs/BOXSCENE.md")),
    ("docs/API.md", include_str!("../../../docs/API.md")),
    ("docs/QUICKSTART.md", include_str!("../../../docs/QUICKSTART.md")),
    ("docs/TUTORIAL.md", include_str!("../../../docs/TUTORIAL.md")),
    ("docs/XR-ACCEPTANCE.md", include_str!("../../../docs/XR-ACCEPTANCE.md")),
];

/// 单次返回的正文上限：资源 / `doc_read` 超过就截断并提示下钻。
pub const MAX_DOC_CHARS: usize = 60_000;
/// `doc_read` 的缺省上限。
pub const DEFAULT_DOC_CHARS: usize = 12_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// 读到了仓库磁盘上的文件。
    Live,
    /// 没定位到仓库（或文件读不出），用编译期内嵌的快照。
    Embedded,
}

pub struct Repo {
    pub root: Option<PathBuf>,
    pub matrix: Value,
    pub manifest: Value,
    pub api: Value,
}

impl Repo {
    /// 定位仓库根并装载三个生成文件。任何一步失败都退到内嵌快照，不 panic。
    pub fn load() -> Repo {
        let root = resolve_root();
        let read = |rel: &str, embedded: &str| -> Value {
            root.as_ref()
                .and_then(|r| std::fs::read_to_string(r.join(rel)).ok())
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_else(|| {
                    // 内嵌快照在编译期就固定了；它坏了属于构建事故，直接 panic 让测试暴露。
                    serde_json::from_str(embedded).expect("embedded snapshot must be valid JSON")
                })
        };
        Repo {
            matrix: read("capability-matrix.json", EMBEDDED_MATRIX),
            manifest: read("demo-manifest.json", EMBEDDED_MANIFEST),
            api: read("api-surface.json", EMBEDDED_API),
            root,
        }
    }

    /// 数据来自哪里：只有三个生成文件**全部**从磁盘读到才算 live。
    pub fn source(&self) -> Source {
        let live = self.root.as_ref().is_some_and(|root| {
            ["capability-matrix.json", "demo-manifest.json", "api-surface.json"]
                .iter()
                .all(|rel| root.join(rel).is_file())
        });
        if live {
            Source::Live
        } else {
            Source::Embedded
        }
    }

    /// 读一份文档正文。`rel` 必须是仓库内相对路径。
    pub fn read_text(&self, rel: &str) -> Result<String, String> {
        let rel = safe_rel(rel)?;
        if let Some(root) = &self.root {
            let path = root.join(&rel);
            if path.is_file() {
                return std::fs::read_to_string(&path).map_err(|e| format!("读取 {} 失败: {e}", rel.display()));
            }
        }
        let key = rel.to_string_lossy().replace('\\', "/");
        if key == "README.md" {
            return Ok(EMBEDDED_README.to_string());
        }
        EMBEDDED_DOCS
            .iter()
            .find(|(path, _)| *path == key)
            .map(|(_, text)| text.to_string())
            .ok_or_else(|| format!("文档不存在: {}（live 仓库未定位，或该文档只在仓库内可读）", rel.display()))
    }

    /// README 正文（live 优先）。
    pub fn readme(&self) -> String {
        self.read_text("README.md").unwrap_or_else(|_| EMBEDDED_README.to_string())
    }

    /// 仓库内的绝对路径；不在仓库内或路径非法时为 `None`。
    pub fn path(&self, rel: &str) -> Option<PathBuf> {
        let rel = safe_rel(rel).ok()?;
        self.root.as_ref().map(|root| root.join(rel))
    }

    /// 证据文件是否存在。live 时看磁盘，否则回退到矩阵里记录的 `exists`。
    pub fn evidence_exists(&self, rel: &str, recorded: Option<bool>) -> bool {
        match self.path(rel) {
            Some(path) => path.exists(),
            None => recorded.unwrap_or(false),
        }
    }

    /// 生成文件相对其源码是否过期（true = 过期）。不在仓库内时为 `None`。
    pub fn freshness(&self) -> Freshness {
        let root = match &self.root {
            Some(root) => root,
            // 没有仓库可读：数据是内嵌快照，过期与否无从判断（null），但来源必须如实说。
            None => return Freshness { source: json!("embedded"), ..Freshness::default() },
        };
        let mtime = |rel: &str| std::fs::metadata(root.join(rel)).and_then(|m| m.modified()).ok();
        let stale = |generated: &str, sources: Vec<Option<SystemTime>>| -> Option<bool> {
            let generated_at = mtime(generated)?;
            Some(sources.into_iter().flatten().max().is_some_and(|t| t > generated_at))
        };
        let matrix_sources: Vec<Option<SystemTime>> = std::iter::once(mtime(
            "tools/build-capability-matrix.mjs",
        ))
        .chain(
            self.matrix["capabilities"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|c| c["evidence"].as_array().into_iter().flatten())
                .filter_map(|e| e["ref"].as_str())
                .filter_map(|r| mtime(r))
                .map(Some),
        )
        .collect();
        let manifest_sources = vec![
            mtime("tools/build-demo-manifest.mjs"),
            mtime("tools/demo-manifest-lib.mjs"),
            walk_newest(&root.join("examples"), &["html"]),
        ];
        let api_sources = [
            "crates/boxengine-wasm/src",
            "crates/boxengine-gameplay-wasm/src",
            "js/src",
            "php/src",
        ]
        .iter()
        .map(|dir| walk_newest(&root.join(dir), &["rs", "ts", "php"]))
        .collect();
        Freshness {
            source: match self.source() {
                Source::Live => json!("live"),
                Source::Embedded => json!("embedded"),
            },
            capability_matrix: to_flag(stale("capability-matrix.json", matrix_sources)),
            demo_manifest: to_flag(stale("demo-manifest.json", manifest_sources)),
            api_surface: to_flag(stale("api-surface.json", api_sources)),
        }
    }

    /// 文档索引。live 时枚举磁盘，否则只列内嵌的那几份。
    pub fn doc_index(&self) -> Value {
        let mut files: Vec<(String, u64)> = Vec::new();
        if let Some(root) = &self.root {
            collect_md(&root.join("docs"), &root.to_string_lossy(), &mut files);
            for name in ["README.md", "CHANGELOG.md", "ENGINE-UPGRADE-2027.md", "PLAN.md", "PRODUCT_PLAN.md", "API_DOCUMENTATION.md", "THREEJS_COMPARISON.md", "UPGRADE-PLAN.md"] {
                if let Ok(meta) = std::fs::metadata(root.join(name)) {
                    files.push((name.to_string(), meta.len()));
                }
            }
        } else {
            files.push(("README.md".to_string(), EMBEDDED_README.len() as u64));
            for (path, text) in EMBEDDED_DOCS {
                files.push(((*path).to_string(), text.len() as u64));
            }
        }
        files.sort();
        let bucket = |prefix: &str| -> Vec<Value> {
            files
                .iter()
                .filter(|(path, _)| path.starts_with(prefix) && !path[prefix.len()..].is_empty())
                .map(|(path, size)| json!({ "path": path, "bytes": size }))
                .collect()
        };
        let readme = self.readme();
        json!({
            "note": "path 可带 #章节名 直接取一节，如 README.md#已验证可用；超过上限会截断。",
            "readme_sections": headings(&readme),
            "primary": [
                { "path": "README.md", "what": "当前真实能力（已验证可用 / 尚未实现）、快速开始、项目结构、测试" },
                { "path": "docs/QUICKSTART.md", "what": "上手" },
                { "path": "docs/CAPABILITIES.md", "what": "设备能力检测与回退策略" },
                { "path": "docs/BOXSCENE.md", "what": ".boxscene v1 规范与安全策略" },
                { "path": "docs/API.md", "what": "API 文档" },
                { "path": "docs/TUTORIAL.md", "what": "教程" },
                { "path": "docs/XR-ACCEPTANCE.md", "what": "WebXR 真机验收清单" },
            ],
            "embedded_only_note": if self.root.is_none() { "未定位到仓库：只能读 README 与 primary 里的文档；ADR / Spike / 计划需要 live。" } else { "" },
            "docs": bucket("docs/"),
            "root_docs": files.iter().filter(|(path, _)| !path.starts_with("docs/"))
                .map(|(path, size)| json!({ "path": path, "bytes": size })).collect::<Vec<_>>(),
        })
    }
}

#[derive(Debug)]
pub struct Freshness {
    pub source: Value,
    /// `Some(true)` = 过期，`Some(false)` = 最新，`None` = 无法判断。
    pub capability_matrix: Option<bool>,
    pub demo_manifest: Option<bool>,
    pub api_surface: Option<bool>,
}

impl Default for Freshness {
    fn default() -> Self {
        Freshness {
            source: json!("embedded"),
            capability_matrix: None,
            demo_manifest: None,
            api_surface: None,
        }
    }
}

impl Freshness {
    pub fn to_json(&self) -> Value {
        let flag = |v: Option<bool>| match v {
            Some(true) => json!("stale"),
            Some(false) => json!("fresh"),
            None => Value::Null,
        };
        json!({
            "source": self.source,
            "note": "stale = 生成文件比它的源码旧；重新生成就行（见 dev_guide build-and-test）。",
            "capability_matrix": flag(self.capability_matrix),
            "demo_manifest": flag(self.demo_manifest),
            "api_surface": flag(self.api_surface),
        })
    }
}

fn to_flag(v: Option<bool>) -> Option<bool> {
    v
}

/// `doc_read` 工具：空路径 = 索引；`path#章节` = 取一节；否则整篇（截断）。
pub fn doc_read(args: &Value) -> Result<Value, String> {
    let repo = Repo::load();
    let max_chars = args["max_chars"].as_u64().unwrap_or(DEFAULT_DOC_CHARS as u64).clamp(500, MAX_DOC_CHARS as u64) as usize;
    let path = args["path"].as_str().unwrap_or("").trim();
    if path.is_empty() {
        return Ok(repo.doc_index());
    }
    let (file, section) = match path.split_once('#') {
        Some((file, section)) => (file, Some(section)),
        None => (path, None),
    };
    let text = repo.read_text(file)?;
    let (body, truncated, headings_list) = match section {
        Some(name) => {
            let body = extract_section(&text, name)
                .ok_or_else(|| format!("{file} 里找不到章节 {name:?}；可用章节见 doc_read {{}} 的 readme_sections / 调用时不带 #"))?;
            (body, false, Vec::new())
        }
        None => {
            let list = headings(&text);
            if text.chars().count() > max_chars {
                (text.chars().take(max_chars).collect::<String>(), true, list)
            } else {
                (text, false, list)
            }
        }
    };
    Ok(json!({
        "path": path,
        "source": match repo.source() { Source::Live => "live", Source::Embedded => "embedded" },
        "truncated": truncated,
        "note": if truncated { "已截断；用 path#章节名 取更小的一节，或调大 max_chars。" } else { "" },
        "headings": headings_list,
        "text": body,
    }))
}

/// 文档里的标题清单（行号 + 级别 + 文本），供 `path#章节` 下钻。
pub fn headings(text: &str) -> Vec<Value> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let trimmed = line.trim_start();
            if !trimmed.starts_with('#') {
                return None;
            }
            let level = trimmed.chars().take_while(|c| *c == '#').count();
            let title = trimmed[level..].trim();
            if title.is_empty() || level > 6 {
                return None;
            }
            Some(json!({ "line": index + 1, "level": level, "title": title }))
        })
        .collect()
}

/// 取一个 markdown 章节：从标题行到下一个级别 ≤ 它的标题之前。
pub fn extract_section(text: &str, name: &str) -> Option<String> {
    let name = name.trim();
    let lines: Vec<&str> = text.lines().collect();
    let (start, level) = lines.iter().enumerate().find_map(|(index, line)| {
        let trimmed = line.trim_start();
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        (hashes > 0 && hashes <= 6 && trimmed[hashes..].trim() == name).then_some((index, hashes))
    })?;
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, line)| {
            let trimmed = line.trim_start();
            let hashes = trimmed.chars().take_while(|c| *c == '#').count();
            hashes > 0 && hashes <= level
        })
        .map_or(lines.len(), |(index, _)| index);
    Some(lines[start..end].join("\n").trim_end().to_string())
}

/// 仓库内相对路径校验：拒绝绝对路径、`..`、盘符与前缀（防止经工具读任意文件）。
pub fn safe_rel(rel: &str) -> Result<PathBuf, String> {
    let rel = rel.trim().replace('\\', "/");
    if rel.is_empty() {
        return Err("路径为空".into());
    }
    let path = PathBuf::from(&rel);
    if path.is_absolute() || rel.starts_with('/') {
        return Err(format!("只接受仓库内相对路径: {rel}"));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            _ => return Err(format!("路径含非法成分（.. / 盘符 / 前缀）: {rel}")),
        }
    }
    Ok(path)
}

/// 仓库根：`BOXENGINE_ROOT` → cwd 向上 → exe 向上。判据是根下有 `capability-matrix.json`。
pub fn resolve_root() -> Option<PathBuf> {
    let is_repo = |path: &Path| path.join("capability-matrix.json").is_file();
    if let Ok(dir) = std::env::var("BOXENGINE_ROOT") {
        let candidate = PathBuf::from(dir);
        if is_repo(&candidate) {
            return Some(candidate);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(root) = cwd.ancestors().find(|ancestor| is_repo(ancestor)) {
            return Some(root.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.ancestors().skip(1).find(|ancestor| is_repo(ancestor)) {
            return Some(root.to_path_buf());
        }
    }
    None
}

/// 目录下（递归）指定扩展名文件的最新修改时间。
pub fn walk_newest(dir: &Path, extensions: &[&str]) -> Option<SystemTime> {
    let mut newest: Option<SystemTime> = None;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // node_modules / 构建产物体量巨大且不是源码。
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with('.') && name != "node_modules" && name != "target" {
                    stack.push(path);
                }
            } else if extensions.iter().any(|ext| path.extension().is_some_and(|e| e == *ext)) {
                if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                    newest = Some(newest.map_or(modified, |prev| prev.max(modified)));
                }
            }
        }
    }
    newest
}

fn collect_md(dir: &Path, root: &str, out: &mut Vec<(String, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_md(&path, root, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            if let Ok(meta) = entry.metadata() {
                let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                out.push((rel, meta.len()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_snapshots_parse() {
        for text in [EMBEDDED_MATRIX, EMBEDDED_MANIFEST, EMBEDDED_API] {
            assert!(serde_json::from_str::<Value>(text).is_ok());
        }
        assert!(EMBEDDED_README.contains("## 已验证可用"));
        assert!(EMBEDDED_README.contains("## 尚未实现"));
    }

    #[test]
    fn load_finds_the_repo_from_the_crate_dir() {
        // cargo test 的 cwd 是 crate 目录：向上两级就是仓库根。
        let repo = Repo::load();
        assert_eq!(repo.source(), Source::Live, "测试应在仓库内运行");
        assert!(repo.root.as_deref().unwrap().join("crates").is_dir());
        assert_eq!(repo.freshness().source, "live");
    }

    #[test]
    fn safe_rel_rejects_escapes() {
        assert!(safe_rel("docs/API.md").is_ok());
        assert!(safe_rel("docs\\API.md").is_ok());
        for bad in ["../other/secret.txt", "docs/../../x", "/etc/passwd", "C:/Windows/win.ini", "", "a/./b/.."] {
            assert!(safe_rel(bad).is_err(), "{bad} 应被拒绝");
        }
    }

    #[test]
    fn sections_and_headings() {
        let text = "# Top\n\nintro\n\n## Alpha\n\na1\n\n### Sub\n\ns1\n\n## Beta\n\nb1\n";
        let alpha = extract_section(text, "Alpha").unwrap();
        assert!(alpha.starts_with("## Alpha") && alpha.contains("s1") && !alpha.contains("b1"));
        assert!(extract_section(text, "Nope").is_none());
        let list = headings(text);
        assert_eq!(list.len(), 4);
        assert_eq!(list[1]["title"], "Alpha");
        assert_eq!(list[1]["line"], 5);
    }

    #[test]
    fn doc_read_index_section_and_truncation() {
        let index = doc_read(&json!({})).unwrap();
        assert!(index["primary"].is_array());
        let section = doc_read(&json!({"path": "README.md#尚未实现（**不要**在生产中依赖）"})).unwrap();
        assert!(section["text"].as_str().unwrap().contains("BoxUniverse 旧格式兼容"));
        let short = doc_read(&json!({"path": "README.md", "max_chars": 500})).unwrap();
        assert_eq!(short["truncated"], true);
        assert!(doc_read(&json!({"path": "nope.md"})).is_err());
        assert!(doc_read(&json!({"path": "../Cargo.toml"})).is_err());
        assert!(doc_read(&json!({"path": "README.md#no such"})).is_err());
    }
}
