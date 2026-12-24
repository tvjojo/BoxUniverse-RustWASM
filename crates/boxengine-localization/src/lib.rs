//! > **Ported from BoxUniverse** (`boxuniverse-localization`, Apache-2.0, same authors), 2026-12-13.
//! > Source logic is copied verbatim. Changes: crate paths rewritten (`boxuniverse_localization` → `boxengine_localization`).
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

//! # BoxUniverse Localization System
//!
//! Localization system providing multi-language support, string tables,
//! and variable interpolation.

use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LocalizationError {
    #[error("Locale not found: {0}")]
    LocaleNotFound(String),
    #[error("Key not found: {0}")]
    KeyNotFound(String),
    #[error("Table not found: {0}")]
    TableNotFound(String),
}

pub type LocalizationResult<T> = Result<T, LocalizationError>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Locale {
    pub identifier: String,
    pub name: String,
    pub is_right_to_left: bool,
}

impl Locale {
    pub fn new(identifier: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            name: name.into(),
            is_right_to_left: false,
        }
    }

    pub fn with_rtl(mut self) -> Self {
        self.is_right_to_left = true;
        self
    }
}

impl Default for Locale {
    fn default() -> Self {
        Self::new("en-US", "English (US)")
    }
}

#[derive(Debug, Clone, Default)]
pub struct LocalizedString {
    pub key: String,
    pub values: HashMap<String, String>,
}

impl LocalizedString {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            values: HashMap::new(),
        }
    }

    pub fn add_value(&mut self, locale_identifier: &str, value: impl Into<String>) {
        self.values.insert(locale_identifier.to_string(), value.into());
    }

    pub fn get_value(&self, locale_identifier: &str) -> Option<&str> {
        self.values.get(locale_identifier).map(|s| s.as_str())
    }

    pub fn interpolate(&self, locale_identifier: &str, variables: &HashMap<String, String>) -> Option<String> {
        let template = self.get_value(locale_identifier)?;
        let mut result = template.to_string();

        for (key, value) in variables {
            result = result.replace(&format!("{{{}}}", key), value);
        }

        Some(result)
    }
}

#[derive(Debug, Clone, Default)]
pub struct StringTable {
    pub table_name: String,
    pub entries: HashMap<String, LocalizedString>,
}

impl StringTable {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            table_name: name.into(),
            entries: HashMap::new(),
        }
    }

    pub fn add_entry(&mut self, entry: LocalizedString) {
        self.entries.insert(entry.key.clone(), entry);
    }

    pub fn get_entry(&self, key: &str) -> Option<&LocalizedString> {
        self.entries.get(key)
    }

    pub fn get_entry_mut(&mut self, key: &str) -> Option<&mut LocalizedString> {
        self.entries.get_mut(key)
    }

    pub fn remove_entry(&mut self, key: &str) -> Option<LocalizedString> {
        self.entries.remove(key)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn get_value(&self, key: &str, locale_identifier: &str) -> Option<&str> {
        self.get_entry(key).and_then(|e| e.get_value(locale_identifier))
    }
}

#[derive(Debug, Clone, Default)]
pub struct LocalizationManager {
    locales: HashMap<String, Locale>,
    string_tables: HashMap<String, StringTable>,
    current_locale: String,
}

impl LocalizationManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_locale(&mut self, locale: Locale) {
        self.locales.insert(locale.identifier.clone(), locale);
    }

    pub fn get_locale(&self, identifier: &str) -> Option<&Locale> {
        self.locales.get(identifier)
    }

    pub fn set_current_locale(&mut self, identifier: &str) -> LocalizationResult<()> {
        if !self.locales.contains_key(identifier) {
            return Err(LocalizationError::LocaleNotFound(identifier.to_string()));
        }
        self.current_locale = identifier.to_string();
        Ok(())
    }

    pub fn current_locale(&self) -> &str {
        &self.current_locale
    }

    pub fn add_string_table(&mut self, table: StringTable) {
        self.string_tables.insert(table.table_name.clone(), table);
    }

    pub fn get_string_table(&self, name: &str) -> Option<&StringTable> {
        self.string_tables.get(name)
    }

    pub fn get_string_table_mut(&mut self, name: &str) -> Option<&mut StringTable> {
        self.string_tables.get_mut(name)
    }

    pub fn remove_string_table(&mut self, name: &str) -> Option<StringTable> {
        self.string_tables.remove(name)
    }

    pub fn get_value(&self, table_name: &str, key: &str) -> Option<&str> {
        let table = self.get_string_table(table_name)?;
        table.get_value(key, &self.current_locale)
    }

    pub fn get_value_with_fallback(&self, table_name: &str, key: &str, fallback_locale: &str) -> Option<&str> {
        let table = self.get_string_table(table_name)?;

        table
            .get_value(key, &self.current_locale)
            .or_else(|| table.get_value(key, fallback_locale))
    }

    pub fn interpolate(&self, table_name: &str, key: &str, variables: &HashMap<String, String>) -> Option<String> {
        let table = self.get_string_table(table_name)?;
        let entry = table.get_entry(key)?;
        entry.interpolate(&self.current_locale, variables)
    }

    pub fn interpolate_with_fallback(
        &self,
        table_name: &str,
        key: &str,
        variables: &HashMap<String, String>,
        fallback_locale: &str,
    ) -> Option<String> {
        let table = self.get_string_table(table_name)?;
        let entry = table.get_entry(key)?;

        entry
            .interpolate(&self.current_locale, variables)
            .or_else(|| entry.interpolate(fallback_locale, variables))
    }

    pub fn locale_count(&self) -> usize {
        self.locales.len()
    }

    pub fn table_count(&self) -> usize {
        self.string_tables.len()
    }

    pub fn available_locales(&self) -> Vec<&Locale> {
        self.locales.values().collect()
    }
}

pub struct LocalizationBuilder {
    default_locale: Locale,
    fallback_locale: String,
    tables: Vec<StringTable>,
}

impl LocalizationBuilder {
    pub fn new(default_locale: Locale) -> Self {
        Self {
            default_locale,
            fallback_locale: "en-US".to_string(),
            tables: Vec::new(),
        }
    }

    pub fn with_fallback(mut self, fallback: impl Into<String>) -> Self {
        self.fallback_locale = fallback.into();
        self
    }

    pub fn add_table(mut self, table: StringTable) -> Self {
        self.tables.push(table);
        self
    }

    pub fn build(self) -> LocalizationManager {
        let mut manager = LocalizationManager::new();
        manager.register_locale(self.default_locale);
        for table in self.tables {
            manager.add_string_table(table);
        }
        manager
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locale() {
        let locale = Locale::new("zh-CN", "Chinese (Simplified)");

        assert_eq!(locale.identifier, "zh-CN");
        assert_eq!(locale.name, "Chinese (Simplified)");
        assert!(!locale.is_right_to_left);
    }

    #[test]
    fn test_locale_rtl() {
        let locale = Locale::new("ar", "Arabic").with_rtl();

        assert!(locale.is_right_to_left);
    }

    #[test]
    fn test_localized_string() {
        let mut ls = LocalizedString::new("greeting");
        ls.add_value("en-US", "Hello");
        ls.add_value("zh-CN", "你好");

        assert_eq!(ls.get_value("en-US"), Some("Hello"));
        assert_eq!(ls.get_value("zh-CN"), Some("你好"));
        assert_eq!(ls.get_value("de"), None);
    }

    #[test]
    fn test_localized_string_interpolate() {
        let mut ls = LocalizedString::new("welcome");
        ls.add_value("en-US", "Welcome, {name}!");

        let mut vars = HashMap::new();
        vars.insert("name".to_string(), "Player".to_string());

        let result = ls.interpolate("en-US", &vars);
        assert_eq!(result, Some("Welcome, Player!".to_string()));
    }

    #[test]
    fn test_string_table() {
        let mut table = StringTable::new("ui");

        let mut entry = LocalizedString::new("button_start");
        entry.add_value("en-US", "Start");
        entry.add_value("zh-CN", "开始");
        table.add_entry(entry);

        assert_eq!(table.entry_count(), 1);
        assert_eq!(table.get_value("button_start", "en-US"), Some("Start"));
        assert_eq!(table.get_value("button_start", "zh-CN"), Some("开始"));
    }

    #[test]
    fn test_string_table_remove() {
        let mut table = StringTable::new("ui");

        let entry = LocalizedString::new("button_start");
        table.add_entry(entry);
        table.remove_entry("button_start");

        assert_eq!(table.entry_count(), 0);
    }

    #[test]
    fn test_localization_manager_register_locale() {
        let mut manager = LocalizationManager::new();

        manager.register_locale(Locale::new("en-US", "English"));
        manager.register_locale(Locale::new("zh-CN", "Chinese"));

        assert_eq!(manager.locale_count(), 2);
    }

    #[test]
    fn test_localization_manager_set_locale() {
        let mut manager = LocalizationManager::new();
        manager.register_locale(Locale::new("en-US", "English"));
        manager.register_locale(Locale::new("zh-CN", "Chinese"));

        manager.set_current_locale("zh-CN").unwrap();
        assert_eq!(manager.current_locale(), "zh-CN");
    }

    #[test]
    fn test_localization_manager_set_invalid_locale() {
        let mut manager = LocalizationManager::new();

        let result = manager.set_current_locale("invalid");
        assert!(result.is_err());
    }

    #[test]
    fn test_localization_manager_get_value() {
        let mut manager = LocalizationManager::new();
        manager.register_locale(Locale::new("en-US", "English"));

        let mut table = StringTable::new("ui");
        let mut entry = LocalizedString::new("button_start");
        entry.add_value("en-US", "Start");
        table.add_entry(entry);

        manager.add_string_table(table);
        manager.set_current_locale("en-US").unwrap();

        let value = manager.get_value("ui", "button_start");
        assert_eq!(value, Some("Start"));
    }

    #[test]
    fn test_localization_manager_get_value_fallback() {
        let mut manager = LocalizationManager::new();
        manager.register_locale(Locale::new("en-US", "English"));

        let mut table = StringTable::new("ui");
        let mut entry = LocalizedString::new("button_start");
        entry.add_value("en-US", "Start");
        table.add_entry(entry);

        manager.add_string_table(table);
        manager.set_current_locale("en-US").unwrap();

        let value = manager.get_value_with_fallback("ui", "button_start", "en-US");
        assert_eq!(value, Some("Start"));
    }

    #[test]
    fn test_localization_manager_interpolate() {
        let mut manager = LocalizationManager::new();
        manager.register_locale(Locale::new("en-US", "English"));

        let mut table = StringTable::new("ui");
        let mut entry = LocalizedString::new("welcome");
        entry.add_value("en-US", "Welcome, {name}!");
        table.add_entry(entry);

        manager.add_string_table(table);
        manager.set_current_locale("en-US").unwrap();

        let mut vars = HashMap::new();
        vars.insert("name".to_string(), "Player".to_string());

        let result = manager.interpolate("ui", "welcome", &vars);
        assert_eq!(result, Some("Welcome, Player!".to_string()));
    }

    #[test]
    fn test_localization_manager_available_locales() {
        let mut manager = LocalizationManager::new();
        manager.register_locale(Locale::new("en-US", "English"));
        manager.register_locale(Locale::new("zh-CN", "Chinese"));

        let locales = manager.available_locales();
        assert_eq!(locales.len(), 2);
    }

    #[test]
    fn test_localization_builder() {
        let manager = LocalizationBuilder::new(Locale::new("en-US", "English"))
            .add_table({
                let mut table = StringTable::new("ui");
                let entry = LocalizedString::new("button_start");
                table.add_entry(entry);
                table
            })
            .build();

        assert_eq!(manager.locale_count(), 1);
        assert_eq!(manager.table_count(), 1);
    }
}
