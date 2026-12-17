# 规范 07：测试与验收

- 状态：定稿（§1 分层表初始化时按语言回填）
- 日期：2026-12-17（2026-12-17 增补 §6 AI 自测义务与 §7 UI 测试配方）

## 1. 测试分层（按项目性质裁剪，裁剪须注明理由）

| 层 | 对象 | 手段 |
|---|---|---|
| 单元 | crate 内部纯逻辑(解析、切分、哈希、配置迁移、路径映射等) | 随源码内联 `#[cfg(test)] mod tests`,`cargo test --workspace --locked` |
| 集成与基准 | 跨 crate 契约、原子落盘与缓存往返、长文纯逻辑链路 | crate `tests/` 目录;性能基准 `xtask bench` / `examples/perf*.rs`（p95 超预算非零退出） |
| 契约/协议 | 与外部系统（API/文件格式）的行为等价性 | **fixture 录制回放**（禁 CI 直连外部服务） |
| UI / 端到端 | 用户可感知行为（交互、布局、无障碍语义） | `cpui-test` Harness 无窗口行为测试（`crates/aimio-app/tests/`）+ `examples/shot.rs` 离屏自检图 + 所有者目测;纪律见 §6/§7 与 standards/10 |
| 验收 | 阶段交付 | 逐条执行 phase 文档"验收场景" + 记入报告 |

## 2. 硬性测试义务（不达不算完成）

1. **复现先行**：修 bug 必须先写"能复现的失败测试"，再修复；该测试永久保留。
2. **外部契约 fixture 化**：涉及外部 API/格式的，正常路径 + 错误/重试 + 取消/中断三类路径都要有用例；fixture 入 `fixtures/`，来源与抓取日期在文件头注明。
3. **格式兼容**：对外文件格式定稿后，历史版本样例入 `fixtures/`，CI 断言"旧样例可读且语义不变"。
4. **崩溃/中断安全**：涉及持久化写入的模块必须有"写入中途被杀后数据可读/可恢复"用例。
5. **权限/安全负路径**（如适用）：越权用例清单化，全部必须"拒绝且留痕"。

## 3. 确定性与可复现

- 时间、随机源、外部 id 一律注入（可替换），保证测试可复现。
- 禁止测试访问网络、依赖外部服务状态；外部交互一律回放/打桩。

## 4. 验收流程

- **验收以真实交付形态验证：检查绿 ≠ 完成。** 静态门禁（fmt/lint/test）通过只代表"可以开始验收"，不代表"验收通过"；
  行为类交付必须按真实使用方式跑一遍，UI 类交付按 standards/10 交付循环（所有者目测，启用时）。
- 每阶段验收 = 逐条执行 phase 文档"验收场景" + 《阶段进度报告》记录结果。
- 验收一票否决项：phase 文档中标注"一票否决"的场景；未通过不得打 `phase-N.end` tag。
- 覆盖率：核心模块行覆盖率目标 ≥ 70%（报告披露、不设卡）；不达标的模块在进度报告说明原因。

## 5. 回归纪律

- flaky 测试即修或隔离（标记 ignore + 登记问题），禁止长期带 flaky 绿灯。
- 门禁命令固定为 §1 表格中的组合，CI 与本地一致；门禁输出日志不入库。

## 6. AI 自测义务（项目 AI 开发占主，UI/行为改动必看）

**能自测的，AI 交付前必须自测；不能自测的，明确交所有者实机验证。** 每个 Q 任务 / Phase 工作单元的
「自验方式」写清覆盖了哪类自测与测试名，不能只写「测试通过」。收尾交接按证据分级
`passed / failed / skipped / blocked / not run`，并列出未自测项与验证人。

| 改动类型 | 最小自测义务（不达不算完成） |
|---|---|
| 纯逻辑（解析/切分/配置/缓存/文件） | 单元或集成测试覆盖正常 + 失败/边界路径；修 bug 先写复现测试（§2） |
| 交互 / 界面行为 | Harness 行为测试：1 条主路径 + 1 条失败/空/禁用路径（如适用）；按角色/名称操作，不靠坐标硬点 |
| 快捷键 / 输入 / 焦点 / 无障碍 | `shortcut` / `type_text` / `compose` / `focused` 或 role·name·state 断言 |
| 布局 / 对齐 / 尺寸 | rect 几何断言或像素探针（偏离 1px 即红），不靠截图目测 |
| 视觉 / 排版变化 | 先跑 `examples/shot.rs` 生成 PNG 自查，再交所有者目测；不默认加像素金图 |
| 长文档 / 列表 / 缩略 / 滚动热路径 | 跑对应 `perf` 场景并记录数字（p95 预算 16.7ms，超预算进程失败） |
| 新页面 / 新 surface | 登记进离屏页冒烟清单（`tests/smoke_pages.rs`），亮/暗首帧可渲染 |

**只能交所有者/实机验证（不追求自测）**：主观视觉精修、真实窗口启动/滚轮手感、系统输入法候选窗、
原生文件对话框外观、真实代理/网络/翻译服务、真机安装包。

**默认不做**：逐像素金图门禁（`assert_snapshot`）——与 standards/10 §5 一致，确需时先写 ADR 论证维护成本。

## 7. UI 测试配方（`crates/aimio-app/tests/common/mod.rs`）

测试文件顶部 `mod common;`，用工具箱减少样板：`Fixture`（临时工作区，Drop 自动清理）、
`open(page, path, workspace, dark, size)`（统一 Harness 入口）、`wait_until` / `wait_background`
（后台解析/翻译真实时间推进）、`label("key")`（取 `aimio_i18n::tr` 文案）、`rgb_at` / `ink_pixels` /
`count_rgb`（像素探针）、`PAGES`（离屏页冒烟清单）。**新测试用工具箱，存量测试逐步替换，不一次性重写。**

| 要测什么 | 配方要点 |
|---|---|
| 点击闭环 | `harness.click(Role::Button, label("..."))` → 断言状态/可见文案 → 必要时 `settle()` |
| 空 / 禁用 / 失败 | 用公开入口构造空工作区、无配置、禁用状态，断言对应空态文案或 disabled/`read_only` |
| 右键菜单 / 悬浮 | `secondary_click` / `hover` 后 `get(Role::MenuItem, ...)` 或等 `advance(Duration)` 看 tooltip |
| 键盘 / 全局快捷键 | `harness.shortcut(Shortcut::command('s'))`；文本域内快捷键同样走 `harness.shortcut` |
| 输入法组合 | `click` 聚焦输入框 → `compose("ni hao")`（无障碍 value 仍是不含 preedit 的已提交文本）→ `type_text("你好")` 提交 |
| 焦点 / 无障碍 | `harness.focused()` 取当前焦点；`get` 严格匹配恰好一个，查询本身即验证 role/name 可达 |
| 文件对话框打桩 | 触发动作后取返回 `FrameOutput.file_dialog` 的 `id`，写入 `harness.ctx.input.file_dialog = Some((id, vec![path]))`，再 `frame()` |
| 剪贴板 | 动作返回的 `FrameOutput.clipboard` 断言内容；粘贴前把文本放进 `harness.ctx.input.text` |
| 拖拽 / 滚动 / 缩放 | `drag_at` / `scroll_at` / `resize`；几何断言用 `Element.rect()`，像素用探针 |
| 动效 | `Setup::new().motion(true)` + `advance(Duration)`/`settle()`；默认关闭动效、时间只在测试推动时流逝 |
| 后台线程落地 | `wait_until(&mut harness, ms, "说明", |h| ...)` 持续画帧直到条件成立（文档解析/翻译/扫描） |
| 自检截图 | `cargo run -p aimio-app --example shot -- --page <page> --out tmp/shots/x.png`；`--theme dark`、`--workspace` 可配 |

**一键自检**：`cargo xtask selfcheck`（五连门禁）；`--perf` 追加 release 性能场景；`--shots` 追加标准页面
自检图到 `tmp/shots/selfcheck/`。CI 仍跑固定五连，不引入计时门禁。
