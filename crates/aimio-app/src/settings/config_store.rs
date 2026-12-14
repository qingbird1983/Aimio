//! 配置文件写回:统一入口,失败只提示不中断(与原版 `App::save_config` 口径一致)。

use aimio_i18n::{Text, fill, tr};

use crate::app::App;

/// 写回配置文件;写入失败时给原因(不中断当前操作)。
///
/// `config_file` 为 `None`(配置目录不可用 / 坏文件改名失败)时本次会话禁止写盘
/// ——防止默认配置覆盖用户的 key(原版坏文件保护口径,见 boot.rs)。
pub(crate) fn save_config(app: &mut App) {
    // 配置变了的直接消费者是翻译引擎：先按新配置重建 provider / 缓存作用域，
    // 再写盘。写盘失败（或配置目录不可用）也不影响本次会话的设置生效。
    app.refresh_translation_engine();
    let Some(path) = app.config_file.clone() else {
        return;
    };
    if let Err(error) = app.config.save(&path) {
        app.message = Some(fill(
            tr(app.locale, Text::ConfigWriteFailed),
            &[("error", &error.to_string())],
        ));
    }
}
