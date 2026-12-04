//! 侧栏毛玻璃：真正的窗口级透明 + Windows 合成器（DWM）模糊。
//!
//! 三层缺一不可，缺哪层都「看不出效果」：
//! 1. **清屏透明**：`WindowBackgroundAppearance::Blurred` 让 DirectComposition 交换链
//!    （`DXGI_ALPHA_MODE_PREMULTIPLIED`）清成全透明，窗口内容才能带 alpha；
//! 2. **合成器模糊**：同一调用在 Windows 后端下发
//!    `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`，由 DWM 模糊窗口**背后**；
//! 3. **根表面不留底色**：`gpui-component` 的 `WindowState` 插件会给整窗表面精修一层
//!    `.bg(theme.background)`（见其 `RootPlugin::style`）。这层是纯不透明的，只要它还在，
//!    第 1、2 步做得再对，看到的也永远是那块白底——**这才是前几版「毛玻璃无效」的真因**。
//!
//! 第 3 层要在 `Root` 上覆盖：`Root` 的 `refine_style` 在插件之后应用，把 `background`
//! 改成透明即可盖掉插件底色。但 `Root` 此刻正在渲染（我们就是根视图的子树），当场
//! `update` 会撞租借 panic，所以推迟到本轮渲染结束后再改。
//!
//! 本模块**不画任何壁纸贴图**：贴图只会盖住合成器给出的真模糊。

use gpui_kit::base::Root;
use gpui_kit::gpui::{
    Context, Fill, Styled as _, Window, WindowBackgroundAppearance, transparent_black,
};

/// 把毛玻璃开关应用到窗口。配置变化时调一次即可（DWM 调用有系统开销）。
pub(crate) fn apply(window: &mut Window, glass: bool, cx: &mut Context<crate::app::App>) {
    window.set_background_appearance(if glass {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    });
    clear_root_surface(window, glass, cx);
}

/// 覆盖 `Root` 表面的底色：开毛玻璃时置透明，关掉时交还主题色（`None` 表示不覆盖，
/// 插件给的主题底色继续生效）。
fn clear_root_surface(window: &Window, glass: bool, cx: &mut Context<crate::app::App>) {
    let Some(root) = window.root::<Root>().flatten() else {
        return;
    };
    let surface = glass.then(|| Fill::Color(transparent_black().into()));
    // 渲染期间改 Root 会撞 `Entity::update` 的租借检查，放到本轮效果结束后。
    cx.defer(move |cx| {
        root.update(cx, |root, cx| {
            root.style().background = surface;
            cx.notify();
        });
    });
}
