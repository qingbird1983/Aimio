//! 侧栏毛玻璃的可见背景层（Q-017 返工）。
//!
//! 实测（2026-12-05，Windows build 26300）：`WindowBackgroundAppearance::Blurred` /
//! `MicaBackdrop` 的 DWM 调用成功，但 gpui-pre 0.3.15 的 DirectComposition 合成层把
//! 窗口内容输出为不透明——把窗口移到蓝色壁纸区域后侧栏依旧是纯色，DWM 背景透不出来。
//! 因此改走确定性路径：读取系统壁纸，在侧栏画一层壁纸贴图 + 半透明着色层，
//! 开关与不透明度设置立即产生可见变化。窗口层仍保留 Blurred 调用，
//! 待框架修复后可叠加真模糊，不会冲突。

use std::path::PathBuf;

/// Windows 始终缓存当前壁纸到这里（无扩展名，内容是 JPEG/PNG）：
/// 比读注册表更稳——不依赖外部命令，也不受壁纸路径含中文影响。
#[cfg(target_os = "windows")]
pub(crate) fn wallpaper_path() -> Option<PathBuf> {
    let cached = PathBuf::from(std::env::var_os("APPDATA")?)
        .join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    cached.is_file().then_some(cached)
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn wallpaper_path() -> Option<PathBuf> {
    None
}

use gpui_kit::gpui::{
    AnyElement, Hsla, IntoElement, ObjectFit, ParentElement as _, Styled as _, StyledImage as _,
    div, img,
};

/// 侧栏毛玻璃可见层：壁纸贴图 + 半透明着色。
/// 关闭时返回空层；开启时贴图透明度由 `alpha` 反向驱动——不透明度越低壁纸越明显。
pub(crate) fn layer(wallpaper: Option<PathBuf>, glass: bool, alpha: f32, tint: Hsla) -> AnyElement {
    if !glass {
        return div().into_any_element();
    }
    // 壁纸只在着色层下隐约透出：叠「壁纸 → 着色」两层，导航文字保持可读。
    // 不透明度设置越低，壁纸透出越多（下限保证不会盖住文字）。
    let picture_alpha = (1.0 - alpha).clamp(0.15, 0.6) * 0.6;
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .children(wallpaper.map(|path| {
            div().absolute().inset_0().child(
                img(path)
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Cover)
                    .opacity(picture_alpha),
            )
        }))
        .child(div().absolute().inset_0().bg(tint))
        .into_any_element()
}
