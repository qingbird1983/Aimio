# aimio-cli

Markdown 后端核心的无头 CLI（`aimio-core`，Phase-18 / ADR-0019）。零 `cpui`、零 `aimio-app`、零窗口依赖。

- 用法：`aimio-core <command> [options]`；`--input <path|->`、`--output <path>`、`--format json|jsonl|text`。
- v1 命令：`capabilities` / `schema` / `parse` / `document` / `outline` / `links` / `footnotes` / `layout` /
  `scene` / `validate` / `version` / `help`。
- 契约：统一 envelope `{"schema":"aimio.core/v1","ok":...,"command":...,"data|error":...,"warnings":[]}`；
  错误码与退出码映射（0 成功、2 参数/输入错误、3 不支持/超限、4 IO/权限、1 内部错误）；默认只读、无网络。
- 只做参数解析、端口注入（确定性 `FixedMetrics`/无头媒体桩/占位文案）、调用 `aimio-markdown` 公开入口、
  序列化与错误映射；业务逻辑不在本 crate。设计见 `docs/design/specs/phase-18/02-core-cli-and-agent-groundwork.md`。
- 测试：`cargo test -p aimio-cli`（含 CLI 行为与零 UI 依赖守卫）。
