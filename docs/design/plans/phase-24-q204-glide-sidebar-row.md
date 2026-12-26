# Phase-24 · Q-204-J 侧栏文件树选中高亮平滑游走（glide）

- 何时读：做侧栏文件树选中高亮、或继续迁移 `motion::glide` 时。
- 状态：实现完成、待所有者实机验收（2026-12-27）。
- 范围：roadmap §3.1 Q-204 余项「列表选中高亮接 `motion::glide`」——侧栏文件树（工作区根行/条目行）选中高亮接入共享 `motion::glide` 出口；分组头（主页/资料库）当前分组底色照旧即时绘制。

## 1 目标

侧栏文件树切换选中项或折叠/展开树时，选中高亮块从旧行平滑滑到新行（跨行、可打断、可反向）；`reduce_motion`（`theme.motion == 0`）直达目标。高亮块在内容坐标系中随行滚动，不需要在滚轮里补偿。

## 2 实现

- `workspace/sidebar/paint.rs`：新增 `pub(crate) struct RowSelection { pub(crate) top, pub(crate) height }`；`render_row(..., selection: Option<RowSelection>)`：选中块由树传入本行坐标系位置，行内只画与 `[0, row_h]` 相交的段（文字之前、行容器裁剪内、`pointer_events_none`）；整块落在本行内才带 `radius_sm` 圆角，跨行段用直角；悬停底色只在 `hovered && !row.selected` 时画；`selection.is_none() && row.selected`（分组头）即时画选中底色。
- `workspace/sidebar/tree.rs`：`ROW_HEIGHTS_KEY = "sidebar-row-heights"` 用 `ui.local_mut` 记录上一帧实际行高；按行高前缀和算每行内容坐标 `prefix[index]`；选中索引只取 `RowKind::Workspace` / `RowKind::Entry` 且 `paint_row(...).selected` 的行（分组头不参与，否则根视图下「资料库」分组头先于树行命中）；`top = motion::glide(ui, "sidebar-selected-block", prefix[index] + 1.)`，块高 `(heights[index] - 2.).max(0.)`；每行传 `RowSelection { top: block_top - prefix[index], height: block_height }`；本帧不可见行高度重置为 `row_height` 并写回。

## 3 行为与边界

- 选中块跨行滑动：新帧块沿弹簧从旧行顶部追到新行顶部，中帧旧行底部仍有段、新行底部未满（像素测试断言）。
- 共享块只负责文件树行（工作区/条目）；分组头（主页/资料库）的当前分组底色即时绘制，保持原行为。
- 悬停底色保持原样（选中行不叠加悬停底色）；块不拦截指针，键盘语义不变。
- 行数变化时高度缓存重置为 `row_height`；折叠动画中的行高相差一帧（下一帧校正）；块高下限 0。
- `reduce_motion`（`theme.motion == 0`）直达目标；连续改目标可打断、可反向。

## 4 自验（2026-12-27）

- `cargo test -p aimio-app --lib sidebar`：29 passed（含新 `sidebar_tree_selection_highlight_glides_between_rows`）。
- `cargo test -p aimio-app --test sidebar_standard`：3 passed。
- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0。
- `cargo test --workspace --locked --offline --no-fail-fast`：107 targets，1254 passed / 0 failed / 1 ignored（`tmp\q204j-test.log`）。
- `scripts/check-size` 通过（2 项既有提醒：briefs 82>30、tmp 274>20）；`scripts/check-secrets` 通过（376 文件）。

## 5 未覆盖 / 后续

- 分段/tab 为官方自带滑条，不重复接入。
- SideSheet 无使用场景，评估顺延（不建）。
- 组件阶梯逐项评估（设置页原生控件 / 弹层按钮）留后续。
- 静帧 `shot` 不适用（仅过渡帧坐标平滑，末帧外观与改前一致）；实机目测待所有者验收。
- 安装版未重建（沿用所有者暂不构建的要求）；0.1.0 未升。
