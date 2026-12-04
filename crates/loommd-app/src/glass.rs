//! 侧栏毛玻璃：交给 Windows 合成器（DWM）做真模糊。
//!
//! 做法与参考实现（quiet-md / zed 的 `gpui_windows::apply_background_appearance`）一致：
//! - 窗口背景设为 `WindowBackgroundAppearance::Blurred`，Windows 后端调
//!   `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`，由 DWM 模糊窗口**背后**
//!   的桌面 / 其它窗口；
//! - gpui 的 DirectComposition 交换链是 `DXGI_ALPHA_MODE_PREMULTIPLIED`，非 Opaque 时清屏色
//!   为全透明，所以场景里没被不透明 quad 覆盖的地方是真透明，DWM 的模糊能透出来；
//! - 侧栏只铺一层半透明底色（`rail_alpha`），主区铺不透明底色保证正文可读。
//!
//! 因此本模块**不画任何壁纸贴图**：贴图只会盖住合成器给出的真模糊，看起来像假毛玻璃。

use gpui_kit::gpui::{Window, WindowBackgroundAppearance};

/// 把毛玻璃开关应用到窗口。配置变化时调一次即可（DWM 调用有系统开销）。
pub(crate) fn apply(window: &Window, glass: bool) {
    window.set_background_appearance(if glass {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    });
}
