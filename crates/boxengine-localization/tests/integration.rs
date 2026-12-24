// Ported from BoxUniverse (Apache-2.0, same authors), 2026-12-13; copied verbatim, crate paths rewritten.
use boxengine_localization::*;
use std::collections::HashMap;

#[test]
fn locale_creation_and_rtl() {
    let en = Locale::new("en-US", "English (US)");
    assert_eq!(en.identifier, "en-US");
    assert!(!en.is_right_to_left);

    let ar = Locale::new("ar", "Arabic").with_rtl();
    assert!(ar.is_right_to_left);
}

#[test]
fn locale_default() {
    let locale = Locale::default();
    assert_eq!(locale.identifier, "en-US");
}

#[test]
fn localized_string_multi_locale() {
    let mut ls = LocalizedString::new("greeting");
    ls.add_value("en-US", "Hello");
    ls.add_value("zh-CN", "你好");
    ls.add_value("ja", "こんにちは");
    assert_eq!(ls.get_value("en-US"), Some("Hello"));
    assert_eq!(ls.get_value("zh-CN"), Some("你好"));
    assert_eq!(ls.get_value("ja"), Some("こんにちは"));
    assert_eq!(ls.get_value("de"), None);
}

#[test]
fn localized_string_interpolation() {
    let mut ls = LocalizedString::new("welcome");
    ls.add_value("en-US", "Welcome, {name}! You have {count} items.");
    let mut vars = HashMap::new();
    vars.insert("name".to_string(), "Alice".to_string());
    vars.insert("count".to_string(), "5".to_string());
    let result = ls.interpolate("en-US", &vars).unwrap();
    assert_eq!(result, "Welcome, Alice! You have 5 items.");
}

#[test]
fn string_table_operations() {
    let mut table = StringTable::new("ui");
    let mut e1 = LocalizedString::new("start");
    e1.add_value("en-US", "Start");
    let mut e2 = LocalizedString::new("quit");
    e2.add_value("en-US", "Quit");
    table.add_entry(e1);
    table.add_entry(e2);
    assert_eq!(table.entry_count(), 2);
    assert_eq!(table.get_value("start", "en-US"), Some("Start"));
    table.remove_entry("quit");
    assert_eq!(table.entry_count(), 1);
}

#[test]
fn localization_manager_locale_switching() {
    let mut mgr = LocalizationManager::new();
    mgr.register_locale(Locale::new("en-US", "English"));
    mgr.register_locale(Locale::new("zh-CN", "Chinese"));
    mgr.set_current_locale("zh-CN").unwrap();
    assert_eq!(mgr.current_locale(), "zh-CN");
    mgr.set_current_locale("en-US").unwrap();
    assert_eq!(mgr.current_locale(), "en-US");
}

#[test]
fn localization_manager_invalid_locale() {
    let mut mgr = LocalizationManager::new();
    assert!(mgr.set_current_locale("xx-YY").is_err());
}

#[test]
fn localization_manager_fallback() {
    let mut mgr = LocalizationManager::new();
    mgr.register_locale(Locale::new("en-US", "English"));
    let mut table = StringTable::new("ui");
    let mut entry = LocalizedString::new("button");
    entry.add_value("en-US", "Click Me");
    table.add_entry(entry);
    mgr.add_string_table(table);
    mgr.set_current_locale("en-US").unwrap();
    let val = mgr.get_value_with_fallback("ui", "button", "en-US");
    assert_eq!(val, Some("Click Me"));
}

#[test]
fn localization_manager_interpolation() {
    let mut mgr = LocalizationManager::new();
    mgr.register_locale(Locale::new("en-US", "English"));
    let mut table = StringTable::new("game");
    let mut entry = LocalizedString::new("score");
    entry.add_value("en-US", "Score: {value}");
    table.add_entry(entry);
    mgr.add_string_table(table);
    mgr.set_current_locale("en-US").unwrap();
    let mut vars = HashMap::new();
    vars.insert("value".to_string(), "100".to_string());
    let result = mgr.interpolate("game", "score", &vars).unwrap();
    assert_eq!(result, "Score: 100");
}

#[test]
fn localization_manager_table_management() {
    let mut mgr = LocalizationManager::new();
    mgr.add_string_table(StringTable::new("ui"));
    mgr.add_string_table(StringTable::new("game"));
    assert_eq!(mgr.table_count(), 2);
    mgr.remove_string_table("ui");
    assert_eq!(mgr.table_count(), 1);
}

#[test]
fn localization_builder_pattern() {
    let mgr = LocalizationBuilder::new(Locale::new("en-US", "English"))
        .with_fallback("en-US")
        .add_table({
            let mut t = StringTable::new("ui");
            let mut e = LocalizedString::new("ok");
            e.add_value("en-US", "OK");
            t.add_entry(e);
            t
        })
        .build();
    assert_eq!(mgr.locale_count(), 1);
    assert_eq!(mgr.table_count(), 1);
}

#[test]
fn localization_available_locales() {
    let mut mgr = LocalizationManager::new();
    mgr.register_locale(Locale::new("en-US", "English"));
    mgr.register_locale(Locale::new("de-DE", "German"));
    mgr.register_locale(Locale::new("fr-FR", "French"));
    let locales = mgr.available_locales();
    assert_eq!(locales.len(), 3);
}
