# P-023 cpui rich_text 的 run 共享段落字号且无基线/边框/圆角覆写

- 场景：Phase-6 W0 调研 ArcMD 行内排版（行内代码 0.875em、`==高亮==` 圆角 2、`kbd` 键帽、
  `sub`/`sup` 0.72em + 基线偏移）时核对 `F:\Warehouse\Github\cpui\crates\cpui\src\rich.rs` /
  `ui/rich_text.rs`。
- 根因：
  1. `rich.rs` 每个段落 runs 共享同一字号，行的行高/步进按段落字号算；`look()` 给 `Code`
     等 run 也只用段落字号（没有 0.875em），`t.code()` 当前渲染的是 Paragraph 字号而非 14px。
  2. `Run`/`Look` 没有基线偏移字段（`sub`/`sup` 不能只靠样式实现）。
  3. `bg()` 的圆角用 `theme.radius_sm`、pad 由 `RunKind` 固定（Code 为 4），没有 run 级
     圆角/pad/边框覆写（高亮圆角 2、kbd 键帽边框无法只靠 builder 做到）。
- 修复 / 预防：
  1. Phase-6 W1/W4 按 `docs/design/specs/phase-6/00-w0-foundation.md` §5 给 cpui 加本地小补丁：
     run 级字号比例、基线偏移、背景圆角/pad、run 边框；改完在 ADR-0007「本地补丁清单」登记。
  2. 在补丁到位前不要用 `t.code()` 冒充最终行内码样式，也不要假定 `text_size` 能按 run 生效。
- 参考：`F:\Warehouse\Github\cpui\crates\cpui\src\rich.rs`、`crates\cpui\src\ui\rich_text.rs`、
  `docs/design/specs/phase-6/00-w0-foundation.md` §2.3 / §5。
- 发生日期：2026-12-16。
