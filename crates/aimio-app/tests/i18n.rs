//! 界面文案接入：独立进程验证 `aimio-i18n` 的切换（crate 内部测试见其 `src/tests.rs`）。

#[test]
fn language_switch_changes_app_text() {
    aimio_i18n::set_locale(aimio_i18n::Locale::EnUs);
    assert_eq!(aimio_i18n::t!("menu-save"), "Save");
    assert_eq!(aimio_i18n::t!("menu-layout-source"), "Source");

    aimio_i18n::set_locale(aimio_i18n::Locale::ZhCn);
    assert_eq!(aimio_i18n::t!("menu-save"), "保存");
    assert_eq!(aimio_i18n::t!("menu-layout-source"), "源码");
}
