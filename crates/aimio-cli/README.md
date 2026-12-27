# aimio-cli

Markdown 后端核心的无头 CLI（`aimio-core`，Phase-18 / ADR-0019）。零 `cpui`、零 `aimio-app`、零窗口依赖。

- 用法：`aimio-core <command> [options]`；`--input <path|->`、`--output <path>`、`--format json|jsonl|text`。
- 只读命令：`capabilities` / `schema` / `parse` / `document` / `outline` / `links` / `footnotes` / `layout` /
  `scene` / `validate` / `version` / `help`。
- 主功能命令（Q-205-B）：
  - `edit --input <md|-> --ops <json|-> [--in-place]`：按顺序应用 JSON ops（模型位置：`block` id + 可选
    `children`/`cell` + 字节 `offset`）；支持 `replace_all` / `toggle_format` / `set_link` / `apply_link` /
    `insert_text` / `delete_selection` / `paste` / `set_block_kind` / `move_block` / `delete_block` /
    `block_markdown` / `edit_source_block` / `set_code_language` / `set_callout_head` / `table_edit`；输出新文档
    （JSON `data.markdown`，`--format text` 输出纯 Markdown），`--in-place` 原子写回输入文件（与 stdin/`--output` 互斥）。
  - `export --input <md|-> --to <markdown|text|html>`：导出规范化 Markdown / 可读纯文本 / 语义化 HTML 片段；
    默认 stdout，`--output` 原子写派生文件且禁止指向原文件。
  - `batch --input <jsonl|->`：每行 `{"id","command","args"}`，每行响应一个 envelope（`id` 在最前）；坏行/失败命令
    逐行隔离不影响后续行；`args` 布尔 `true` 转 flag、`false`/`null` 省略、对象/数组序列化为 JSON 字符串传入。
- 契约：统一 envelope `{"schema":"aimio.core/v1","ok":...,"command":...,"data|error":...,"warnings":[]}`；
  错误码与退出码映射（0 成功、2 参数/输入错误、3 不支持/超限、4 IO/权限、1 内部错误）；默认只读、无网络；
  写盘仅显式 `--output` 或 `edit --in-place`（同目录临时文件 + rename 原子替换）。
- 只做参数解析、端口注入（确定性 `FixedMetrics`/无头媒体桩/占位文案）、调用 `aimio-markdown` 公开入口、
  序列化与错误映射；业务逻辑不在本 crate。设计见 `docs/design/specs/phase-18/02-core-cli-and-agent-groundwork.md`
  与 `docs/design/plans/phase-25-action-registry.md`。
- 测试：`cargo test -p aimio-cli`（含 CLI 行为、`edit`/`export`/`batch` 契约与零 UI 依赖守卫）。
