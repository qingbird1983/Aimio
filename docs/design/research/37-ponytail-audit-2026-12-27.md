# 37-全仓健康审计(ponytail-audit,2026-12-27,Phase-22 收尾 · Q-204 验收之后)

- 状态:定稿
- 日期:2026-12-27
- 关联:[research/36 上一轮](36-ponytail-audit-2026-12-26.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 · Q-204 / Q-217 · [Phase-23 设计稿](../specs/phase-23/00-unified-preview-baseline.md)
- 何时读:建下一批「删除/瘦身」修复 Q 行认领发现时;核对留档原型、死字段与重复封装清理范围时
- 方法:按 `ponytail-audit` 技能执行的只读静态审查,**不改任何代码**。基线 `3ed9553`(工作区干净;全仓 553 个 `.rs`、约 14.6 万行)。先全仓扫描(`#[allow(dead_code)]`、无调用 `pub`、重复封装),再逐处读文件并 grep 调用点取证;关键结论逐行核实。只审「能删/能简化」,不审正确性。
- 证据:行数为 `(Get-Content).Count` 实测,调用点为全仓 grep 结果。本轮**未运行** `cargo test` / clippy / `scripts/check-size` / `scripts/check-secrets`(只读审计未改代码;留作修复轮门禁)。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读编辑器,Rust 写就,跑在 CPU 渲染 immediate-mode `cpui` 之上。parse→semantic→typeset→scene 唯一渲染基座,四页共用同一活文档与 `LayoutCache`(ADR-0023);逐段翻译并分级缓存、导出 `.zh.md`;另有宫格/列表文档库、无头 CLI `aimio-core`。**本轮假设负载**同前几轮:单人单进程、个人库几百~几千篇 `.md`、千级目录、本地文件为主。

## 按可删行数排序的发现

**1. ✂️ `delete:` 删掉已落地的 W0 原型 `examples/wysiwyg_lab/`(2106 行,另 -2 依赖)**
`crates/aimio-app/examples/wysiwyg_lab/main.rs`(1640 行)、`layout.rs`(466 行);`crates/aimio-app/Cargo.toml:29-30`
- **可删什么:** 两个 example 文件;同时删 app 的 `icu_segmenter`、`unicode-segmentation` 直接依赖(仅 `layout.rs` 用;workspace 依赖仍供 `aimio-markdown` 使用)。
- **依据:** 文件头自述「Phase-10 W0 原型…正式 `richtext/` 组在 W1/W2 落地(复用本原型结论,不直接搬本文件)」;全仓脚本/CI/测试 0 引用,只有历史设计稿与 CHANGELOG 提及;正式实现早已替代。需要留档时 `git show 3ed9553:...` 可取回,不必留在仓库里被持续编译。
- **净删:** ~2,108 行,-2 直接依赖。

**2. ✂️ `delete:` 删掉已撤销功能的动效原型 `examples/motion_lab.rs`(567 行)**
`crates/aimio-app/examples/motion_lab.rs:1-3`
- **可删什么:** 整个 example(567 行)。
- **依据:** 文件头自述「Phase-2 W3 历史留档;2026-12-23 布局过渡已撤销,生产宫格改即时布局…原定稿路径 `ui/motion/layout.rs` 已删除(Q-194),本原型仅供留档、不再接入真实宫格」。历史可从 git 取。
- **净删:** 567 行,-0 依赖。

**3. ✂️ `shrink:` `path_norm.rs` 归一键下沉回 `aimio-workspace::path`(净 ~100 行)**
`crates/aimio-app/src/workspace/path_norm.rs:7-131`(159 行,含 1 测试);`crates/aimio-app/src/workspace/mod.rs:11,27`
- **可删什么:** app 侧自写的 `normalized_parts`/`fold`/`is_separator`/`path_starts_with`/`path_eq`/`relative_under`/`workspace_root_for_normalized`,改为调用后端已有实现(`crates/aimio-workspace/src/path.rs` 的 `folded_path`/`strip_path_prefix`/`same_path`,文件 336 行)。
- **依据:** 两处重复折叠 `.`/`..`、分隔符、大小写与前缀匹配;红线「app 零纯逻辑」,归一键本就该在 `aimio-workspace`。`path_norm` 在 app 内被 10+ 文件调用(file_ops、gallery、document、home、dir_cache),只改实现与门面,调用点签名不变即可。
- **净删:** ~100 行(含测试随实现一起迁走)。

**4. ✂️ `delete:` 去掉 `document_theme` 的测试专用门面残留(~55 行)**
`crates/aimio-app/src/preview/diagram_theme.rs`(35 行,整文件 `#![allow(dead_code)]`);`crates/aimio-app/src/preview/document_theme.rs:142,182,259-260,189-204,265-271`
- **可删什么:** 整个 `diagram_theme.rs`;`DocumentColors.diagram` 字段与构造、相关测试断言;`CalloutTone` / `callout_tone` 与对应测试。
- **依据:** 调色板单一真源已下沉到 `aimio-markdown::render::colors`;`diagram_colors` 与 `callout_tone` 只被 `document_theme.rs` 自身测试引用,正式绘制不读(`editor/view/paint.rs:68` 只用 text/caption/code_line_number/syntax)。
- **净删:** ~55 行(含测试)。

**5. ✂️ `shrink:` 精简 `ui/motion/mod.rs` 的同实现/转发包装(~35 行)**
`crates/aimio-app/src/ui/motion/mod.rs:48-129`(文件 382 行)
- **可删什么:** `panel`(L87-101) 与 `fold`(L65-72) 同实现同参数,留一个并让 18 处 `motion::panel(`、6 处 `motion::fold(` 统一;删恒等映射 `quick_seconds`(L48)、`panel_seconds`(L58)(无外部调用);`glide`(L103)/`snap_glide`(L108) 仅转发 cpui,唯一调用点是本文件——9+7 处调用者直调 `ui.spring`/`ui.snap_spring`;`scroll_jump`(L119)/`scroll_follow`(L124) 同构仅秒数不同,合一。测试随之精简。
- **依据:** 少一层命名,行为不变。`hover`(L74) **保留**:它是「动效只经 `ui::motion`」的唯一出口,页面不得手写 `animate_with`。
- **净删:** ~35 行(含测试)。

**6. ✂️ `shrink:` `normalize_config_paths` 三段重复循环抽 helper(~25 行)**
`crates/aimio-workspace/src/path.rs:149-204`
- **可删什么:** workspaces / recent / recent_workspaces 三段完全同构的 `HashSet`+`filter_map` 循环,抽一个 `dedupe_normalized(&mut Vec<PathBuf>)` 私有 helper。
- **净删:** ~25 行。

**7. ✂️ `shrink:` `OpenMenu` 三处 14 字段构造去重(~20 行)**
`crates/aimio-app/src/ui/menu_system_controls.rs:26-81`
- **可删什么:** `open_at` / `open_anchored` / `open_dropdown` 三处重复的 `OpenMenu { ... }` 字面量,抽私有 helper 填默认值再改 `at`/`anchor`/`align`。
- **净删:** ~20 行。

**8. ✂️ `shrink:` `AnchorOverlayKind::motion_key` 字符串映射可删(~10 行)**
`crates/aimio-app/src/ui/anchor_overlay.rs:14-31`
- **可删什么:** 4 分支 `motion_key` 返回 `&'static str`;给枚举 derive `Hash` 后直接把枚举当 key。
- **净删:** ~10 行。

**9. ✂️ `delete:` `style_key` 只写不读(~9 行)**
`crates/aimio-app/src/richtext/state.rs:60`、`crates/aimio-app/src/richtext/mod.rs:154-161`
- **可删什么:** `style_key` 字段与每帧计算写入的 6 行。
- **依据:** 全仓 grep 只有赋值与自比较,无任何下游读取(`reading_style_key` 是另一件事)。
- **净删:** ~9 行。

**10. ✂️ `delete:` 两个只写不读的版本字段(~5 行)**
`crates/aimio-config/src/model.rs:181-182,200`、`crates/aimio-config/src/legacy.rs:14,40`
- **可删什么:** `ConfigV1.version` 与 `LegacyConfig.version` 及默认值初始化。
- **依据:** 迁移分支在 `crates/aimio-config/lib.rs:449` 直接按 JSON `value.get("version")` 分派;结构体无 `deny_unknown_fields`,serde 忽略旧字段,无行为影响。
- **净删:** ~5 行。

**11. ✂️ `shrink:` 设置导航 labels 数组可删(~3 行)**
`crates/aimio-app/src/settings/nav.rs:34,57`
- **可删什么:** 先 `Section::ALL.map(|s| s.label())` 建数组再 `.zip(labels)`,循环里直接 `section.label()`。
- **净删:** ~3 行。

**12. ✂️ `shrink:` 翻译投影 7/8 参数收进上下文 struct(~10 行,可选)**
`crates/aimio-translate/src/projection.rs:15,120`
- **可删什么:** `project_translation`(7 参)与 `project_blocks`(8 参、`#[allow(clippy::too_many_arguments)]`)的参数表,收进一个上下文 struct 复用。
- **净删:** ~10 行;属 Nice,改动面在签名,单独提 Q 时再做。

## 其余更小的项(未编号)

- `crates/aimio-workspace/src/quick_open.rs:261` `#[allow(clippy::single_range_in_vec_init)]`:改 `[x].to_vec()`/`vec![x]` 去掉 allow(1-2 行)。
- `crates/aimio-app/src/richtext/links.rs:135-171` 命中包围盒手写循环可用迭代器归约(~4 行,收益小)。
- `crates/aimio-app/examples/mem_probe.rs`(328)、`perf.rs`(197)、`perf_gallery.rs`(105)、`shot.rs`(210)是活的自验工具,**不删**。
- 220 个 ≥80 行函数、79 处 `#[allow(clippy::too_many_arguments)]` 属既有风格,(Q-206 已登记),本轮不逐条重复,只报「删了无损失」项。
- 有 `#[allow(dead_code)]` 但**不应删**的:`crates/aimio-markdown/src/render/highlight/lexer/mod.rs:207-233` `TokenKind` 4 个变体(Text/Inserted/Deleted/Warning)——`SyntaxColors::of` 被 `crates/aimio-app/src/editor/view/paint.rs:194` 实际调用,穷尽 match 需要这些分支;`crates/aimio-app/src/md_base/types.rs:4 #![allow(unused_imports)]` 是门面重导出,属设计。

## 已核实无问题的重点链路(留档)

- `cpui-icons` 全仓仅 `crates/aimio-app/Cargo.toml:12` 与根 `Cargo.toml:35` 声明,源码 `cpui_icons` 0 引用;cpui 自身已依赖它 → 删 app 直接依赖即可(**-1 依赖**,~1 行)。
- `resvg` 实际使用(`crates/aimio-markdown/src/media/image/svg/mod.rs:13` `use resvg::usvg`);`markdown` crate 用于 `crates/aimio-markdown/src/parse/mod.rs:27`,均非冗余。
- `bg_pool`(std 无线程池)被 `crates/aimio-app/src/gallery/folder_summary.rs:111,128` 与 `crates/aimio-app/src/workspace/sidebar/dir_cache.rs:329` 使用,保留。
- `gallery` 的 `Spring`/`spring_curve` 与过渡是活路(cpui `ui.spring` 是键控单值,不等价),保留。
- `crates/aimio-app/src/workspace/doc_viewport.rs`(74 行)是 UI 薄端口,几何公式在核心 `query::scroll_anchor`/`scroll_offset_for`,边界合规;`richtext/scroll_sync.rs` 的 byte↔anchor 只在 app 有调用者,无重复,不报。
- 调用点核对:`motion::panel` 18 处 / `motion::fold` 6 处 / `motion::glide` 9 处 / `motion::snap_glide` 7 处 / `motion::hover` 仅 `crates/aimio-app/src/shell/title_bar.rs:126` 1 处。

## Verdict / Lean / Not checked

Verdict: 静态扫描后,可删/可简化集中在三类:①已落地的留档原型(`examples` 两处 ~2673 行,占估算九成);②核心已有、UI 仍留的门面/只写字段(`diagram_theme`、`CalloutTone`、`style_key`、两个 `version` 字段);③同构小包装(`ui/motion` 转发与同实现、重复循环、重复结构体构造)。无新增依赖需求;删除项均无行为变化(引用点已全查)。修复轮按 1→12 顺序推进即可。

Lean: `net: -2,950 lines, -3 deps possible.`

Not checked: `crates/aimio-app` 的 `settings/*` 其余、gallery transition/list 细节、`shell/*`、`translate/*` 会话窗口化;`aimio-markdown` 的 parse/document/typeset/media 大块(上轮刚全量审过,本轮只抽查);`docs/` 文档内容、`installer/*.iss`、`scripts/`;未运行构建/测试/门禁/实机 UI。

## 更新记录

- 2026-12-27:初稿(基线 `3ed9553`;只读静态审计;12 条编号项 + 其余小项;汇总约 -2,950 行 / -3 deps possible)。
- 2026-12-27:修复轮(Q-218)完成——编号 1–11 与未编号小项全部修复,源码无旧名残留;编号 12(projection 参数 struct,Nice/可选)未做,留待单独 Q。实测(代码 diff,未含文档):41 个文件 +227 / -3226 行,-3 直接依赖;门禁:fmt / clippy(-D warnings)/ 全量测试(107 targets 1254 passed / 0 failed / 1 ignored)/ check-size / check-secrets 全部通过;实现完成待所有者验收(明细见 CHANGELOG Q-218)。
- 2026-12-27:所有者验收通过;安装版重建 `dist\aimio-md-0.1.0-setup.exe` 8,378,659 B（`target\release\aimio-md.exe` 22,056,960 B,0.1.0 未升);Q-218 封存,编号 12 留后续可选。
