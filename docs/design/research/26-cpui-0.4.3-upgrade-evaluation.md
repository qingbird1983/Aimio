# 26-cpui 0.4.3 升级调研（破坏性、净收益与验证）

- 状态：定稿（调研结论；是否升级待所有者决定）
- 日期：2026-12-21
- 关联：[ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md) · [standards/02 附录 A](../standards/02-coding.md) ·
  [research/21 0.4.0 升级评估](21-cpui-0.4-upgrade-evaluation.md) · [AIMIO-MD-SNAPSHOT](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md)
- 何时读：决定是否把 cpui 快照从 0.4.0 升到 0.4.3、下次同步上游、或排期采纳上游新 API 时

## 1. 背景与问题

本仓 UI 层（`aimio-app`）依赖 `third_party/cpui/` 固定快照：基线 `v0.4.0`（commit `e8edd7a`），
4 个 crate，**0 个本地源码补丁**（见 `AIMIO-MD-SNAPSHOT.md`）。上游已发布 0.4.1 / 0.4.2 / 0.4.3。
本次回答：

1. 升级到 0.4.3 对现有代码、测试、视觉有没有破坏或回归；
2. 相对 0.4.0 真正的底层优化与收益是什么；
3. 哪些 changelog 条目其实是上游自己引入又撤掉的，不能算升级收益。

## 2. 方法与来源

- 来源（一手）：本机上游仓（路径见 `local/paths.md`）`DEEIX-AI/cpui`，经代理拉取 tags：
  - `v0.4.1` = `f55564ceb466976c5690eb4fb09cecd810c00519`（2026-12-20）
  - `v0.4.2` = `f2b57e66f11c2049b12cb95cb533d5fa3a7117e1`（2026-12-20）
  - `v0.4.3` = `ae6d2bc025c683f51bcf5d7adc9455a03985db60`（tag 对象；指向 release merge `1ae45c6`，2026-12-21）
- 源码级：`git diff v0.4.0 v0.4.3`（`crates/cpui`、`cpui-render`、`cpui-icons`、`cpui-test`、根清单），
  逐项核对公开 API、运行时逻辑与新增依赖。
- 实测（仓库外临时副本，未改本仓）：用 `v0.4.3` 快照替换 `third_party/cpui`（0 本地补丁，直接替换），
  更新 `Cargo.lock` 后跑 `fmt` / `clippy -D warnings` / `check` / `test --workspace --locked --offline` /
  `check-size` / `check-secrets`，并生成 5 个标准页离屏截图与 0.4.0 基线逐像素比较。
- 可信度边界：tag 源码与临时副本实测为一手；触控板/IME 手感、真机 ClearType/DWM 表现、长文档与宫格
  性能/内存尚未实机复测；未联网核对 crates.io 0.4.3 状态。

## 3. 上游 0.4.1 → 0.4.3 的净变化（相对 0.4.0）

### 3.1 先排除：被 0.4.3 回滚、**不是**相对 0.4.0 的收益

- **Windows DXGI/D3D11 呈现**：0.4.1 引入 DXGI swap chain（#545），0.4.2 改脏矩形 `Present1`（#573），
  0.4.3 全部移除，回到 GDI `softbuffer`（#579）。本仓 0.4.0 本来就是 GDI，`present_with_damage`、
  `GdiFlush`、2 秒空闲释放呈现缓冲在 0.4.0 已有（grep 源码确认）。所以 changelog 中“消除 Win11 MPO/FXAA
  悬停抖动、无边框 DWM 拉伸模糊、D3D11 驱动内存”只是消除 0.4.1/0.4.2 自己引入的回归，**升级净收益为 0**
  （但也说明 0.4.0 直接跳到 0.4.3 可以绕过这批风险）。
- **文字渲染**：0.4.2 的 linear-sRGB 字形混合、分数 DPI 仅纵向 hinting、按 ink 亮度选覆盖曲线、5-tap 等
  被 0.4.3 恢复回 0.4.0 基线（#579）。净观感 = 0.4.0（系统 ClearType 对比度变化见 3.2）。
- 其余 0.4.1 新增的官方菜单/combobox/rich_text/tabs/reorderable 等组件能力，本仓已按 Q-161 改用应用层
  自研控件，不构成即得收益。

### 3.2 真正保留的优化与新能力（相对 0.4.0 的净收益）

| 项 | 来源 | 对本项目意义 |
|---|---|---|
| 字形缓存每代软上限随显示缩放平方增长（1× 2 MiB → 最高 4 MiB/代） | 0.4.2 引入，0.4.3 保留 | 125%~200% DPI 下混合 CJK/大字号少换出字形；上限提高（内存敏感项，但封顶 4 MiB） |
| 轮廓 scaler 缓存 8 → 24 条 | 0.4.2 保留 | 混合字号/字重/多语言长文减少重复建 scaler |
| coverage mask 混合走 `wide` 循环（x86-64 AVX2，标量回退） | 0.4.2 保留 | 圆角/掩码填充渲染路径的 CPU 优化（未实测帧耗时） |
| 圆角 2×2 子像素 SDF 覆盖（fills/clips/渐变/恢复角） | 0.4.2 保留 | 小半径圆角更平滑、无接缝；全 UI 有细微视觉变化 |
| 渐变在 premultiplied linear sRGB 插值 | 0.4.2 保留 | 渐变中间色不再发灰；本仓 `gallery/card/folder.rs` 卡片渐变会轻微变色 |
| RGBA 放大改 premultiplied 双线性插值（`scale_rgba`） | 0.4.2 保留 | 影响 `ui.image` 缩放（预览图片、lightbox、provider logo）与彩色 emoji；`paint_layer::pixels_scaled` 自绘位图仍走最近邻，不受影响 |
| Windows ClearType 对比度读取/监听 + `FontSystem::set_text_contrast` | 0.4.2 保留 | 跟随 `SPI_GETFONTSMOOTHINGCONTRAST`；系统默认 1400 时与 0.4.0 相同，用户调过对比度时字重跟随系统并触发重绘 |
| `FontPreload` / `FontSystem::from_preload` / `Renderer::{with_preload, offscreen_with_preload}` | 0.4.1 新增 | 可把字体发现/打开放后台线程预载，缩短启动阻塞；不接无自动收益（候选） |
| OpenType font features：`FontFeature`/`FontFeatures`、`FontSet/Stack::features` | 0.4.1 新增 | 可按需开启 `zero`/`tnum`/风格集等（数值对齐、代码连字候选） |
| `Ui::spring*`/`Spring`、`MotionEffect(s)`/`Theme::with_motion_effect(s)`、`Ui::reveal` | 0.4.1 新增 | 自定义控件弹簧、按效果关闭内建动效、惰性淡出并移出输入/焦点/无障碍；本仓已有自研弹簧与淡出，不强制替换（候选） |
| `Frame::cell_ascii_run`、`CellSpan`/`Frame::cell_char_in` | 0.4.1/0.4.2 新增 | 等宽网格 ASCII 批量绘制、宽字形借空格；本仓文本绘制未走 Frame cell API，暂无即得收益 |
| `col_weights`/`row_weights`、`no_steppers`、`TableRow::response`、`DragOut::files_later`、`Ui::set_decorations` | 0.4.1 新增 | 按需能力（网格弹性列宽、去步进器、整行拖出、延迟文件拖出、运行时切标题栏） |

### 3.3 实际用到组件的 bug fix（可能直接受益）

- `TextInput`（10 处，含设置页）+ `NumberInput`（2 处）：输入法组合期间忽略编辑键，回车/方向等不再误
  提交或移动（#524）。
- `Scroll`（9 处）：触控板连续手势在指针移到邻近滚动区后保持原区域与惯性，不串到旁边面板（#561）。
- `Select`（2 处：设置页语言、模型选择）：弹层在缩放容器下按未缩放本地宽度展开（#564）；选项高亮改为
  单一滑动背景（#541，可见小变化）。
- `Toast`（1 处）：无 action 时 Tab/Shift+Tab 仍能到达关闭按钮（#554）。
- 圆角裁剪容器的边框/焦点环修复（#524）：若用到该路径；普通圆角/焦点环同时受 3.2 的 2×2 覆盖影响。
- 本仓未用/自研替代、修复不适用：官方 `rich_text`（#551 非 ASCII 相邻 run 重叠）、menu/submenu、
  combobox、tabs、table、text_area、reorderable、floating_panel、X11/Wayland 改动（XIM #582 等；
  本仓 Windows 交付无关）。`set_decorations` 窗口框修复仅运行时切换标题栏时相关（本仓不用）。

## 4. 破坏性评估与验证证据

- **公开 API：只增不改**。`git diff v0.4.0 v0.4.3` 抽取全部 `pub` 变化，无删除、重命名或签名改动；
  新增项见 3.2（另有 `Ui::focus_on_open` 等为 0.4.0 已有）。
- **新增公开字段**（`Theme.motion_effects`、`FontSet/FontStack.features`、`FrameOutput.decorations`、
  `FontFeature`/`CellSpan`/`MotionEffects`/`Spring` 等新类型字段）只影响全字段结构体字面量；本仓
  `app_theme` 用 `Theme { ..base }`、`document_fonts` 用 `FontSet::default()` + `FontStack::proportional`、
  `Options::new(...)`，不受影响（实测编译通过）。
- **依赖与 lock**：MSRV 1.89 / edition 2024 不变。`third_party/cpui/Cargo.toml` 新增仅 unix 目标的
  `zed-xim 0.4.0-zed`、`encoding_rs 0.8`；根 `Cargo.lock` 新增 11 个包（`const-random`、
  `const-random-macro`、`core_detect`、`crunchy`、`encoding_rs`、`hashbrown 0.14.5`、`multiversion_no_op`、
  `tiny-keccak`、`xim-ctext`、`xim-parser`、`zed-xim`），4 个 cpui crate 0.4.0 → 0.4.3，并伴随
  `tokio 1.54.2 → 1.54.1` 的 lock 重解析（非本仓直接依赖）。本机 cargo 缓存可离线解析（实测）。
  Windows 构建不编译这批 unix 依赖。
- **临时副本实测**（`%TEMP%\opencode\cpui-upgrade-check`，未改本仓工作树/lock/快照）：

| 项 | 结果 |
|---|---|
| `cargo check --workspace --all-targets --offline` | passed（17s，共享 target） |
| `cargo test --workspace --locked --offline` | passed（app lib 333 + 全部集成/核心测试全绿） |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | passed |
| `cargo fmt --all -- --check` | passed |
| `scripts/check-size` / `scripts/check-secrets` | passed（快照在 `third_party/`，不在源码行数门禁目录） |
| 5 页离屏截图逐像素对比 0.4.0↔0.4.3 | `empty` 8 px、`document` 2250 px（0.179%，max 通道差 10/255）、`preview` 115 px、`settings` 416 px、`settings-appearance` 680 px（max 11/255）；无布局/文案/明显文本变化 |
| 真机窗口走查 / 长文档与宫格 perf / 安装包 | not run（本次仅调研，不改仓库；待升级落地后按交付流程执行） |

- **视觉差异说明**：截图差异极小，来源与 3.2 的 2×2 圆角覆盖、linear-sRGB 渐变、`ui.image` 双线性缩放
  一致；仍需升级后按 standards/10 实机目测（浅/暗主题、125%/150% DPI、设置页信息密集区、宫格卡片、
  预览图片）并确认基准图是否接受。
- **真机额外变量**：本机注册表未见自定义 `FontSmoothingContrast`（按 1400 默认，预计与 0.4.0 字重一致）；
  若用户系统调过 ClearType 对比度，升级后文字粗细会跟随系统（这与 0.4.0 不同，属正向对齐，需知悉）。
- **快照维护成本**：本仓 0 本地补丁，升级 = 直接用 `v0.4.3` 替换 4 crate 源码 + 根文件；需保持快照约定：
  根 `Cargo.toml` 的 `members = ["crates/*"]`（去掉 `tools/*`）、不复制 `crates/cpui/{examples,tests}`、
  解引用上游 LICENSE/NOTICE 符号链接；同步更新 `AIMIO-MD-SNAPSHOT.md`（tag/commit/日期/0 补丁）、
  `THIRD-PARTY-NOTICES.md`、standards/02 附录 A 的 0.4.0 字样、根 `Cargo.toml` 注释、CHANGELOG。

## 5. 结论

- **没有破坏性变更**：公开 API 只增不改，临时副本全门禁与全测试通过；本仓用法（builder、`..base`、
  自绘控件、零本地补丁）无需改业务代码即可升级。
- **升级性质是低风险稳步升级**，净收益为：高 DPI 字形缓存与 scaler/AVX2 渲染细节优化、圆角/渐变/图片
  缩放观感修正、Windows ClearType 对比度对齐，以及一批对我们实际用到的控件生效的 bug fix
  （IME 组合键、触控板滚动、toast 无障碍、select 弹层/高亮）；另有 `FontPreload`/OpenType features 等
  可选新 API。**不是架构级重构**；性能收益未做基准实测，不应仅凭 changelog 宣传口径高估。
- **不要误计**：0.4.3 的 DXGI/MPO/GDI 与文字渲染修复都是撤销 0.4.1/0.4.2 的回归；0.4.0→0.4.3 的
  Windows 呈现与文本渲染基线不变（ClearType 系统对比度对齐除外）。
- **风险可控**：lock 增加的是 unix-only 依赖；唯一需注意的可见变化是圆角/渐变/`ui.image` 细微视觉差、
  select 高亮动画、ClearType 对比度非 1400 的用户机器；均可在实机走查覆盖。

## 6. 对本项目的影响与建议下一步

1. **建议采纳升级**（低风险、有实在修复与少量底层收益）：由所有者确认后按既有 Q 流程立行
   （可作 Q-170）：替换 `third_party/cpui/` 快照为 `v0.4.3` → 更新 `Cargo.lock`/来源与第三方登记文档
   → 全门禁（`fmt` / `clippy -D warnings` / `test --workspace --locked --offline` / `check-size` /
   `check-secrets`）→ `selfcheck --shots` + 实机走查（设置页中文 IME 输入、触控板跨区滚动、125%/150%
   DPI 文本、select 下拉、浅暗主题圆角/卡片渐变/预览图片/lightbox）→ 所有者验收后重建安装版。
2. **候选优化（独立排期，不在升级顺手做）**：
   - `FontPreload` 后台预载字体：启动/首次打开文档的文字初始化阻塞候选（需测启动时间收益）；
   - OpenType features：代码块/数值列 `tnum`/`zero`；`MotionEffects` 细化“减少动态效果”；
     `Ui::reveal` 统一淡出并退出输入/焦点/无障碍；`Slider::min_h`/`Switch::min_w/h`（0.4.0 已有）扩热区；
   - `CellSpan`/`cell_ascii_run`：仅在未来代码网格/等宽文本绘制改走 `Frame` cell API 时评估。
3. **不变的口径**：继续走固定快照 + 0 本地补丁（Q-161 后约定）；不把自研控件换回官方菜单/富文本；
   Linux 专有修复（XIM/Wayland）不影响 Windows 交付。

## 更新记录

- 【2026-12-21：初稿】上游 0.4.1~0.4.3 源码 diff + 仓库外临时副本验证 + 5 页离屏像素对照。
- 【2026-12-21：落地】所有者确认升级（Q-170）：已替换 `v0.4.3` 快照并跑全门禁/自检；实施证据见 CHANGELOG / roadmap（调研结论不变）。
- 【2026-12-21：验收】所有者实机走查未发现差异；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,034,598 B，0.1.0 未升）。
