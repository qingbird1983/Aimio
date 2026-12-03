# xtask

开发自动化（standards/01 §2）：样本文档生成 / 性能预算判定。**不进入发布产物。**

## 用途

- `cargo xtask samples`：生成验收样本文档到 `tmp/samples/`（gitignore 的临时产物）。
  - `sample.md`：中英混排、粗体 / 斜体 / 行内代码 / 链接 / 删除线、任务列表、表格（含对齐）、
    围栏代码块、引用、脚注、图片（SVG 以 data URL 内联，样本自包含）。
  - `long.md`：≥ 10 万字符的长文（重复的 GFM 块单元），用于滚动预算验收。
- `cargo xtask bench`：纯逻辑预算判定——10 万字文档的解析 / 块切分 / 失效判定 / 对照渲染耗时，
  每项 5 轮取中位数与峰值，按预算判定 PASS / FAIL（有 FAIL 时退出码为 1）。

## 安装 / 用法

经 `.cargo/config.toml` 的 alias 调用（固定 release 构建——预算按 release 性能设定）：

```bash
cargo xtask samples
cargo xtask bench
```

### bench 的预算与含义

| 项 | 预算 | 依据 |
|---|---|---|
| `to_mdast`（解析库原始） | 仅报告 | 用于区分"解析库慢"与"自有 AST 构建慢" |
| `parse` | 10 ms | 链路里最重的一项，不得独占链路预算 |
| `split_units` / `plan` / `render_view` | 仅报告 | 当前远低于预算，设定单项预算只会制造噪音 |
| 链路 `parse + split + render` | 16 ms | 编辑停止后触发一次同步，纯逻辑必须落在一帧（16.7ms）内，给 TextView 排版与绘制留余量 |

**已知结果（2026-12-04）**：`parse` 与链路两项**超预算**——10 万字文档解析约 140ms，
且 `to_mdast` 单独就要约 144ms，说明瓶颈在解析库（`markdown` 1.0.0）而非本项目的 AST 构建。
优化方向与触发条件见 roadmap §3 backlog「解析性能」。

**UI 帧耗预算**（滚动 ≤16.7ms、按键到出帧 ≤33ms）无法在 CLI 里量，bench 只打印判定指引：
`cargo run --release -p loommd -- tmp/samples/long.md` → 顶栏「性能 HUD：开」后读 FRAME 与 P95。

## 测试

```bash
cargo test -p xtask            # 样本长度、覆盖块、base64 向量、bench 判定逻辑
```

## 依赖边界

依赖**纯逻辑**产品 crate（`loommd-md` / `loommd-translate` / `loommd-i18n`）做预算判定；
**不依赖 `loommd-app` 或任何 UI / gpui-kit**（standards/01 §2）。
