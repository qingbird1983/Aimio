//! Fluent 语言切换：独立测试进程，避免与 lib 测试共享全局 catalog。

#[test]
fn language_switch_changes_app_text() {
    cpui::i18n::Translations::new()
        .add("zh-CN", include_str!("../locales/zh-CN/app.ftl"))
        .add("en-US", include_str!("../locales/en-US/app.ftl"))
        .install();

    assert_eq!(
        cpui::i18n::languages(),
        vec!["zh-CN".to_owned(), "en-US".to_owned()]
    );

    assert!(cpui::i18n::set_language("en-US"));
    assert_eq!(cpui::t!("Save").to_string(), "Save");
    assert_eq!(cpui::t!("LayoutSource").to_string(), "Source");
    assert_eq!(cpui::t!("CodeCopy").to_string(), "Copy");

    assert!(cpui::i18n::set_language("zh-CN"));
    assert_eq!(cpui::t!("Save").to_string(), "保存");
    assert_eq!(cpui::t!("LayoutSource").to_string(), "源码");
    assert_eq!(cpui::t!("CodeCopy").to_string(), "复制");
}
