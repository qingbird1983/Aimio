# P-009-README-与实现漂移的核对方式

- 日期：2026-12-04（Q-011 文档债轮）
- 环境：根 `README.md` / `docs/design/roadmap/00-roadmap.md` / Windows Git Bash

## 坑 1：早期方案描述会被当成"已实现"留在 README 里

- 现象：Q-001 ~ Q-010 全部落地后，根 README 仍写着「方案设计阶段，尚无可运行产物」「图形界面尚未落地」
  「打开目录（文件树）」「翻译引擎在设置页配置」——后两项从未实现（文件树在 backlog，图形化设置页在
  Q-008 决策里明确未做）。
- 根因：README 在立项时按"目标用法"写；之后每轮只更新 CHANGELOG 与 roadmap（README 按 standards/01 §4
  只在重大变更或与实现明显不符时修订），方案里的目标功能就一直没有被清理。
- 修复：按代码逐条核实后重写——CLI 参数（`boot.rs::parse_args`）、顶栏控件与四种视图
  （`app.rs::render_title_bar` / `render_pane_switch`）、界面文案（`loommd-i18n`）、配置字段与目录
  （`loommd-config`）、派生文件名（`view.rs::export_path` / `cache_path`）、样例路径（`xtask`）。
- 预防：改 README 前先列"每条说法 → 代码落点"，没有落点的删掉；不要凭记忆或 CHANGELOG 改写。

## 坑 2：README 的内容边界是"访客入口"

- standards/01 §4：README 只住访客内容（是什么 / 亮点 / 安装 / 用法入口 / 「更多文档」分区表）；
  状态、看板、待决策等过程内容一律不进。
- 状态段只写"当前可用能力"的事实（可运行的 MVP、Windows 优先），进度与待办指向 roadmap，不复述任务列表。
- 本轮**不新建** `docs/` 对外分区（start / reference）：§5 要求"宁可小而真、不预建骨架"，
  安装与最短用法 README 承载得住；触发条件（对外发布 / 命令与配置面膨胀）记在 roadmap 决策日志。

## 坑 3：安装验证不能写成"正常退出"

- 现象：旧 README 第 3 步是 `cargo run --release` ——「正常退出即安装成功」。
- 根因：不带参数启动会打开空态窗口（「尚未打开文档」）并一直挂着，根本不会退出——这条验证无法执行。
- 修复：换成可执行的最小验证——`cargo xtask samples` 生成样例，再
  `cargo run --release -- tmp/samples/sample.md`，窗口渲染出文档即安装成功。

## 坑 4：Edit 匹配含特殊字符的长表格行会返回 0 匹配

- 现象：对 roadmap 表格行的片段（含 `④`、全角括号、很长的一行）做 Edit 替换时返回
  "Found 0 matches"，而 `grep` 能匹配同样的文本。
- 处置：换更短且唯一的锚点（如只取 `| 进行中 |`）即可成功；不要因为一次失败就改用 sed 硬改整行。
