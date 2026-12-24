//! 多语言字符串表 → JS。字符串表用 JSON 装载：
//!
//! ```json
//! { "name": "ui",
//!   "entries": { "hello": { "en": "Hello", "zh": "你好" },
//!                "lives": { "en": "{n} lives", "zh": "{n} 条命" } } }
//! ```
//!
//! 占位符写法 `{name}`，调用 `t_vars` 时传入 JSON 对象（见该方法文档）。
//!
//! 校验逻辑放在返回 `Result<_, String>` 的自由函数里，host 单测直接测它们：
//! `JsValue` / `JsError` 在非 wasm32 目标上一旦构造就会 panic，不能进测试路径。

use boxengine_localization::{Locale, LocalizationManager, LocalizedString, StringTable};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// 多语言管理器：若干字符串表 + 一个当前语言 + 一个缺省语言（兜底）。
#[wasm_bindgen]
pub struct Localization {
    manager: LocalizationManager,
    default_locale: String,
}

#[wasm_bindgen]
impl Localization {
    /// 以缺省语言创建（缺省语言同时是初始的当前语言）。
    #[wasm_bindgen(constructor)]
    pub fn new(default_locale: &str) -> Localization {
        let mut manager = LocalizationManager::new();
        manager.register_locale(Locale::new(default_locale, default_locale));
        let _ = manager.set_current_locale(default_locale);
        Localization { manager, default_locale: default_locale.to_string() }
    }

    /// 登记一种语言；`right_to_left` 标记从右向左（阿拉伯语、希伯来语等）。
    pub fn register_locale(&mut self, id: &str, name: &str, right_to_left: bool) {
        let mut locale = Locale::new(id, name);
        if right_to_left {
            locale = locale.with_rtl();
        }
        self.manager.register_locale(locale);
    }

    /// 切换当前语言；未登记的语言返回 `false` 且保持不变。
    pub fn set_locale(&mut self, id: &str) -> bool {
        self.manager.set_current_locale(id).is_ok()
    }

    /// 当前语言标识。
    pub fn locale(&self) -> String {
        self.manager.current_locale().to_string()
    }

    /// 缺省语言标识（`t_fallback` 的兜底语言）。
    pub fn default_locale(&self) -> String {
        self.default_locale.clone()
    }

    /// 装载一张字符串表（格式见模块文档）；返回条目数。JSON 不合法时抛错。
    pub fn add_table(&mut self, json: &str) -> Result<u32, JsValue> {
        let table = parse_table(json).map_err(|e| JsValue::from_str(&e))?;
        let count = table.entry_count() as u32;
        self.manager.add_string_table(table);
        Ok(count)
    }

    /// 取当前语言的文本；缺失时返回空串（用 `has` 区分"空串"与"缺失"）。
    pub fn t(&self, table: &str, key: &str) -> String {
        self.manager.get_value(table, key).unwrap_or_default().to_string()
    }

    /// 取当前语言的文本，缺失时回退到缺省语言。
    pub fn t_fallback(&self, table: &str, key: &str) -> String {
        self.manager
            .get_value_with_fallback(table, key, &self.default_locale)
            .unwrap_or_default()
            .to_string()
    }

    /// 取文本并替换 `{name}` 占位符。`vars_json` 形如 `{"n": 3, "player": "Ada"}`
    /// （值可以是字符串或数字）；当前语言缺失时回退缺省语言；JSON 不合法时抛错。
    pub fn t_vars(&self, table: &str, key: &str, vars_json: &str) -> Result<String, JsValue> {
        let vars = parse_vars(vars_json).map_err(|e| JsValue::from_str(&e))?;
        Ok(self
            .manager
            .interpolate(table, key, &vars)
            .or_else(|| self.manager.interpolate_with_fallback(table, key, &vars, &self.default_locale))
            .unwrap_or_default())
    }

    /// 该表里是否有这个键。
    pub fn has(&self, table: &str, key: &str) -> bool {
        self.manager.get_string_table(table).is_some_and(|t| t.get_entry(key).is_some())
    }

    /// 表内条目数；表不存在返回 0。
    pub fn entry_count(&self, table: &str) -> usize {
        self.manager.get_string_table(table).map_or(0, |t| t.entry_count())
    }

    /// 已登记的语言数。
    pub fn locale_count(&self) -> usize {
        self.manager.locale_count()
    }

    /// 已装载的字符串表数。
    pub fn table_count(&self) -> usize {
        self.manager.table_count()
    }

    /// 已登记的语言标识（按字典序，顺序稳定；上游内部是无序表）。
    pub fn available_locales(&self) -> Vec<String> {
        let mut locales: Vec<String> =
            self.manager.available_locales().iter().map(|l| l.identifier.clone()).collect();
        locales.sort();
        locales
    }
}

/// 解析一张字符串表（`{name, entries: {key: {locale: text}}}`）。
fn parse_table(json: &str) -> Result<StringTable, String> {
    let raw: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("字符串表 JSON 解析失败: {e}"))?;
    let object = raw.as_object().ok_or("字符串表必须是一个 JSON 对象")?;
    let table_name = object
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or("字符串表缺少字符串字段 name")?
        .to_string();
    let entries = object
        .get("entries")
        .and_then(|v| v.as_object())
        .ok_or("字符串表缺少对象字段 entries")?;
    let mut table = StringTable::new(table_name);
    for (key, values) in entries {
        let Some(values) = values.as_object() else {
            return Err(format!("条目 {key} 必须是 {{locale: text}} 对象"));
        };
        let mut entry = LocalizedString::new(key);
        for (locale, text) in values {
            let Some(text) = text.as_str() else {
                return Err(format!("条目 {key}[{locale}] 必须是字符串"));
            };
            entry.add_value(locale, text);
        }
        table.add_entry(entry);
    }
    Ok(table)
}

/// 解析占位符变量；空串视为空对象，非字符串值转成其 JSON 文本。
fn parse_vars(vars_json: &str) -> Result<HashMap<String, String>, String> {
    let raw: serde_json::Value = if vars_json.trim().is_empty() {
        serde_json::Value::Object(Default::default())
    } else {
        serde_json::from_str(vars_json).map_err(|e| format!("变量 JSON 解析失败: {e}"))?
    };
    let object = raw.as_object().ok_or("变量必须是一个 JSON 对象")?;
    Ok(object
        .iter()
        .map(|(k, v)| {
            let text = match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            (k.clone(), text)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = r#"{ "name": "ui", "entries": {
        "hello": { "en": "Hello", "zh": "你好" },
        "lives": { "en": "{n} lives", "zh": "{n} 条命" },
        "only_en": { "en": "English only" } } }"#;

    fn loaded() -> Localization {
        let mut l10n = Localization::new("en");
        l10n.register_locale("zh", "中文", false);
        l10n.add_table(TABLE).unwrap();
        l10n
    }

    #[test]
    fn translates_and_switches_locale() {
        let mut l10n = loaded();
        assert_eq!(l10n.t("ui", "hello"), "Hello");
        assert_eq!(l10n.locale(), "en");
        assert!(l10n.set_locale("zh"));
        assert_eq!(l10n.t("ui", "hello"), "你好");
        assert!(!l10n.set_locale("fr"), "未登记语言切换失败");
        assert_eq!(l10n.locale(), "zh", "切换失败后保持原语言");
        assert_eq!(l10n.available_locales(), vec!["en".to_string(), "zh".to_string()]);
    }

    #[test]
    fn missing_key_falls_back_to_default_locale() {
        let mut l10n = loaded();
        l10n.set_locale("zh");
        assert_eq!(l10n.t("ui", "only_en"), "");
        assert_eq!(l10n.t_fallback("ui", "only_en"), "English only");
        assert!(!l10n.has("ui", "nope"));
        assert!(l10n.has("ui", "hello"));
    }

    #[test]
    fn interpolates_variables_in_current_and_fallback_locale() {
        let mut l10n = loaded();
        let vars = r#"{"n": 3}"#;
        assert_eq!(l10n.t_vars("ui", "lives", vars).unwrap(), "3 lives");
        l10n.set_locale("zh");
        assert_eq!(l10n.t_vars("ui", "lives", vars).unwrap(), "3 条命");
        assert_eq!(l10n.t_vars("ui", "only_en", "").unwrap(), "English only");
        assert_eq!(l10n.entry_count("ui"), 3);
        assert_eq!(l10n.table_count(), 1);
    }

    #[test]
    fn invalid_tables_and_vars_report_actionable_errors() {
        assert!(parse_table("{not json").unwrap_err().contains("解析失败"));
        assert!(parse_table("[]").unwrap_err().contains("必须是一个 JSON 对象"));
        assert!(parse_table(r#"{"entries":{}}"#).unwrap_err().contains("缺少字符串字段 name"));
        assert!(parse_table(r#"{"name":"ui"}"#).unwrap_err().contains("缺少对象字段 entries"));
        assert!(parse_table(r#"{"name":"ui","entries":{"k":"v"}}"#)
            .unwrap_err()
            .contains("必须是 {locale: text} 对象"));
        assert!(parse_table(r#"{"name":"ui","entries":{"k":{"en":5}}}"#)
            .unwrap_err()
            .contains("必须是字符串"));
        assert_eq!(parse_table(TABLE).unwrap().entry_count(), 3);

        assert!(parse_vars("[1]").unwrap_err().contains("必须是一个 JSON 对象"));
        assert!(parse_vars("nope").unwrap_err().contains("解析失败"));
        assert!(parse_vars("").unwrap().is_empty());
        let vars = parse_vars(r#"{"n":3,"s":"x","b":true}"#).unwrap();
        assert_eq!(vars["n"], "3");
        assert_eq!(vars["s"], "x");
        assert_eq!(vars["b"], "true");
    }
}
