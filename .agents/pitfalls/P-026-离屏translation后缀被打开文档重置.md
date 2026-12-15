# P-026 离屏 +translation/+both 被打开文档重置 translation_on

- 场景：Phase-6 W2 要真实的译文预览对照 shot / 测试；`offscreen("preview+translation")` / W1 的
  `w1-translation-light.png` 截图实际是原文预览，检查 `app.translation_on` 为 false。
- 根因：`boot::offscreen` 在 `App::new` 后设置 `translation_on`，但首帧 `apply_startup` →
  `switch_to` 打开文档时重置 `translation_on = false`（真实打开文档语义）。
- 修复 / 预防：译文视图必须在文档就绪后切换。新增 `App.offscreen_translation: Option<bool>`
  （`Some(false)` 仅译文 / `Some(true)` 对照），`App::ui` 在 `units_ready` 后调
  `set_translation_view(side)`；测试需断言 `translation_on == true` 再验证译文布局。
  新增离屏后缀时检查截图是否真的落在预期视图，别只看文件名。
- 参考：`crates/aimio-app/src/boot.rs`、`src/app.rs`、`src/workspace/document.rs`。
- 发生日期：2026-12-16。
