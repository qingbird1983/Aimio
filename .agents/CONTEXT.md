# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：框架重选型 cpui → gpui-kit 落文档 + quiet-md 风格参考 + Q-001 workspace 骨架交付）

## 当前状态（对照 roadmap 看板）

- **技术栈：gpui-kit `^0.12`（已锁定）**，方案文档 v2、crate 分层 v2、UI 风格参考 quiet-md 均已落文档（同日完成）。
- **Q-001 完成**（2026-12-04）：cargo workspace 骨架——6 crate（`loommd-md` / `loommd-translate` /
  `loommd-config` / `loommd-i18n` / `loommd-app` / 入口 `loommd`）+ `xtask`。
  三条验收实测通过：fmt ✓ / clippy `-D warnings` ✓（零警告）/ test `--locked` ✓（0 tests 属空壳真实状态）；
  `cargo xtask` alias 实测可用；check-size / check-secrets 通过。
- 看板：Q-001 ✅；Q-002 ~ Q-008 未开始。**Q-002（gpui-kit Windows 风险验证）是其余任务的前置**。
- 治理级别 T1 / 版本控制状态：**已启用 git**（2026-12-04 所有者授权；`main` 分支，bootstrap 提交含
  全部治理骨架 + 设计文档 + Q-001 交付）/ **无远端**（push 待所有者建远端后另行授权）；
  CI（windows-latest 四条命令）配置就位，建远端并 push 后才会真正跑。当前 hash 用 `git log -1` 查。

## 上一轮完成了什么（3~5 条）

- 方案 v2 全套落文档（10 个文件）：方案重写（自绘编辑器与排版引擎取消，自研收窄到对照视图+译文缓存）、
  roadmap（Q 行 ×5 重写、决策 +3、风险簿重写）、standards/01（crate 分层删 loommd-core/loommd-typeset）、
  02（gpui-kit 准入、MSRV 跟随、禁 tokio）、10（真源改 gpui-kit token + quiet-md 风格）、ui/pages.md、
  README、CHANGELOG、local/paths.md（登记 gpui-kit/nsh/quiet-md/cpui 四个本机克隆）。
- Q-001 交付：workspace 根配置（`resolver 2`、edition 2024、`rust-version 1.100`）、
  rust-toolchain.toml（stable）、`.cargo/config.toml`（xtask alias）、每 crate README 说明书。
- 编译验证：gpui-kit 0.12.0 依赖树在 Windows MSVC 上 `cargo check` **实测编译通过**（10m25s，含全量拉取）。
- 踩坑修正：空壳不挂未使用依赖（cargo 1.88+ 会对未使用 manifest/workspace 依赖发警告）——
  gpui-kit 等版本线只登记在 standards/02 附录 A 与 Cargo.toml 注释，随 Q-002/Q-005 真正使用时挂入。

## 下一步（按优先级，注明阻塞项）

1. **Q-002** gpui-kit Windows 风险验证——**阻塞项**，其余任务前置。建议形态：在 `loommd-app` 挂入 gpui-kit
   （届时 workspace.dependencies 登记版本）后，以 `crates/loommd-app/examples/q002-probe.rs` 为原型
   （基于 gpui-kit `examples/markdown` 改造），必测四项：IME 候选窗位置、中文标题粗体、
   10 万字滚动性能（GPU 渲染预算需实测重定）、`h_resizable` 三栏嵌套；并回填 standards/02 HTTP 选型
   （reqwest vs ureq）与 standards/10 token 字段清单。
2. Q-002 通过后 Q-003（解析层，`markdown` vs pulldown-cmark 选型一并定）与 Q-006（编辑器集成）可并行。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- **远端未建**：push 需所有者先建远端仓库并明确授权。
- Markdown 解析库选型（`markdown` mdast 同源 vs pulldown-cmark）——Q-003 定。
- HTTP 客户端选型（reqwest vs ureq）——Q-002 结合 GPUI 异步模型定。
- 10 万字滚动 / 按键响应预算原按 cpui CPU 渲染所定（2ms / 4ms）——Q-002 实测后修正方案 A2/A4。
- "计划引入"依赖（解析库、serde、HTTP 客户端、fluent-bundle、icu_segmenter）引入前补齐 standards/02 附录 A。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）——对外发布前拍板。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **空壳不挂未使用依赖**：cargo 1.88+ 对未使用的 manifest / workspace 依赖发警告；
  依赖版本线唯一登记处是 standards/02 附录 A，挂入时才进 Cargo.toml。
- **rustfmt 默认行宽会折长行**（首轮 fmt 抓到 xtask 一处）——写码时留意 `Some(..) => println!(..)` 这类长单行。
- **gpui-kit 0.x minor 可能破坏 API**：挂入后锁 `^0.12`；接触面收在 `loommd-app`；升级按其 CHANGELOG 核对。
- **上游 GPUI 不要直接对齐**：gpui-kit 对 GPUI 快照精确锁版（CI 校验），只跟随 gpui-kit 版本线。
- **quiet-md 的 Nucleo 图标与品牌素材不在 MIT 范围**：图标一律走 gpui-kit 内置 Lucide（`assets` feature）。
- **不引入 tokio**：用 GPUI 自带异步（`cx.spawn` + `BackgroundExecutor`）。
- **Winc 仍是 GPL-3.0-or-later**：只读学习禁止复制；换 gpui-kit 后降为次要参考。路径见 `local/paths.md`。
- **Windows 上跑 `check-size` / `check-secrets`**：需 Git Bash 且 `cwd` 为项目根；`govern.py` 能自动定位。
- **check-size 的 `SRC_DIRS`**：已覆盖 `crates` `xtask` `loommd`——新增代码目录必须同步补。
- 踩坑索引：本轮两条已写进上面（fmt 行宽、未使用依赖警告），按惯例暂不单独建 pitfalls 条目
  （待真实编码阶段踩坑再按 P-001 起编号）。
