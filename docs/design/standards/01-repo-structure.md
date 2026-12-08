# 规范 01：仓库结构与命名

- 状态：定稿（项目初始化时按 §2 回填代码布局与语言栈细则，回填即修订本篇）
- 日期：2026-12-04
- 何时读：动目录结构/命名/根文件前；建文档分区前（§5 受众分离、§6 元数据）

## 1. 目录布局（治理部分，所有项目一致）

```
/                     仓库根：README.md / AGENTS.md / CHANGELOG.md / LICENSE / .gitignore / .editorconfig
.agents/               AI 开发知识库与交接中枢（规范见其 README；预算以其 §3 为权威）
.agents/skills/       可复用方法沉淀（S-NNN）+ vendored 第三方技能子目录（注明来源与许可证，不计预算）
briefs/                所有者本地输入区（参考/建议/简报；gitignore 整目录永不入库；规则见其 README）
local/                 本机私有权：本机路径登记表（paths.md）、本地脚本、不入库的个人材料
                       （gitignore 整目录；**全仓唯一允许出现个人绝对路径的位置**；登记表模板见模板仓库 SETUP 附录 A）
tmp/                   临时产物（验收演练/运行残留/一次性导出；gitignore；>20 文件 check-size 提醒清理）
docs/                  文档（唯一事实来源），**双层结构**（§5）：
                       直属 = 对外正文（start/guides/reference/internals 等，随软件进度渐进建立，不预建）
                       + 导航层（README.md 文档地图 / AGENTS.md 受众宪法 / glossary.md）+ architecture/（对外）
                       design/ = 开发过程区（roadmap/ 看板 + standards/ 治理；T2 增 plans/ specs/ adr/ research/）
                       docs/design/ 必须有区入口 README；分区登记与元数据规则见 docs/AGENTS.md（T2 起）
docs/assets/           长期入库的图片/二进制资产（>1MB 入库须先写决策记录）
scripts/               构建/检查脚本（CI 用，如 check-size）
installer/             安装包定义（Inno Setup .iss 与中文语言文件），产物进 dist/（不入库）
fixtures/              测试夹具（无则删除本目录）
examples/              示例代码（无则删除本目录）
.github/workflows/    CI 流水线
crates/ xtask/        代码目录（cargo workspace 布局，见 §2）
```

- 空目录不进版本控制——目录随首批内容建立；`fixtures/`、`examples/` 等占位目录不用即删。

## 2. 代码目录预设（初始化时三选一或自定义，回填到本节）

> 自定义布局同样合法，但一经回填即为本规范内容，变更走规范修订（standards/09）。
> **语言栈细则**（源码/测试分目录、工具链默认值、测试分层建议）从模板 `stacks/` 预设选用，
> 回填到本节与 standards/02 §1 / 05 §1——细则与预设冲突时以本节回填结果为准。

**预设 A —— 单包项目**（脚本 / 小应用 / 单库）：

```
src/          全部源码
tests/        测试（与源码分目录；语言生态另有强约定时从惯例并注明）
```

**预设 B —— 单仓多模块**（monorepo：一个仓多种语言或多个包）：

```
packages/     各库/模块——**每包自带 README 说明书**（最低内容：用途 / 安装 / 用法 / 测试命令 / 依赖边界）
              每包内部源码与测试分目录（细则随栈预设回填）
apps/         可执行应用（薄壳，业务逻辑下沉 packages/）
```

**预设 C —— 内核 + 壳**（一个核心库 + 多个入口）：

```
core/ 或 libs/    核心库（零 UI、零入口依赖；说明书要求同预设 B 的每包要求）
apps/             各入口（CLI / 桌面 / Web，只做薄壳）
```

本项目选定：**自定义 —— cargo workspace 布局**

```
crates/          各库——**每 crate 自带 README 说明书**（最低内容：用途 / 安装 / 用法 / 测试命令 / 依赖边界）
                 每 crate 内部 `src/`（源码）+ `tests/`（集成测试）；单元测试随源码 `#[cfg(test)]`
xtask/           开发自动化（测试样本生成、性能基准），不进入发布产物
aimio/          可执行入口（薄壳，只调 `aimio-app`）
根 Cargo.toml    声明 workspace 成员（`crates/*` + `xtask` + `aimio`）与共享依赖版本
```

crate 划分（v2，2026-12-04 框架重选型后修订；按职责分层，UI 与网络各自收口）：

| crate | 职责 | 依赖边界 |
|---|---|---|
| `aimio-md` | Markdown → AST（块 / 行内 / 样式段 + 原文偏移对照） | 只依赖解析库 |
| `aimio-translate` | 块切分与哈希键、原文块→译文块映射、provider 抽象、译文缓存、重试与限流 | 零 UI；**翻译网络只在此 crate**；界面文案取自 `aimio-i18n`（对照视图提示与 provider 错误） |
| `aimio-update` | 应用内更新通道：GitHub Releases 查询、语义版本比较、安装包下载与校验、静默启动升级（ADR-0012） | 零 UI；**更新网络只在此 crate**（2026-12-08 起网络边界由单 crate 扩为翻译 / 更新各收口） |
| `aimio-config` | 配置与状态文件（配置目录、JSON 读写） | 零 UI；只依赖 serde / serde_json |
| `aimio-i18n` | 界面文案（类型安全文案表，zh-CN / en-US） | 零 UI、零依赖 |
| `aimio-app` | 窗口、gpui-kit 组件组装（Editor / TextView / resizable）、对照视图、预览、翻译界面 | 组合以上各 crate + gpui-kit |
| `aimio` | 可执行入口 | 只调 `aimio-app` |

> xtask 的依赖边界（2026-12-04，Q-008 补充）：xtask 是开发自动化工具，可以依赖**纯逻辑**产品 crate
> （`aimio-md` / `aimio-translate`）做预算判定，但**不得依赖 `aimio-app` 或任何 UI / gpui-kit**——
> UI 帧耗预算由 gpui-fps HUD 在真实窗口里读数判定，xtask 只管纯逻辑链路。

> v2 变更：原 `aimio-core`（rope / 选区 / 编辑事务 / 撤销栈）与 `aimio-typeset`（排版 / 折行）
> 取消——两者职责由 gpui-kit 的 `Editor` 与 `TextView` 内部实现（ropey + sum-tree、内置虚拟化）承接，
> 本项目不再自研文本基础设施；gpui-kit 依赖只出现在 `aimio-app`。

**测试分层**（T1 无 standards/07，并入本节）：

- 单元：`#[cfg(test)]` 随源码，覆盖纯逻辑（解析、块映射、缓存键）。
- 集成：每 crate `tests/` 目录，验证对外行为契约。
- doctest：公共 API 示例保持可运行。
- 外部交互一律 mock——翻译 provider 在测试中用假实现，**测试不发真实网络请求**。

## 3. 命名约定

| 对象 | 规则 | 示例 |
|---|---|---|
| 文档文件 | 两位序号 + kebab-case（adr 用 `ADR-NNNN` 前缀，roadmap 阶段用 `phase-N-` 前缀） | `03-critical-seams.md` |
| 源码文件/模块 | 按语言生态惯例（snake_case / camelCase / kebab-case），全仓一致 | snake_case（Rust 惯例） |
| 目录 | kebab-case（语言生态另有强约定时从惯例并在本表注明） | `tool-registry` |
| 分支 | `feat\|fix\|docs\|refactor\|test\|chore/<短横线描述>` | `feat/session-writer` |
| tag | 阶段：`phase-N.start` / `phase-N.end`（annotated，仅 Phase 轨使用）；发布：`vX.Y.Z` | `phase-1.end` |

## 4. 内容纪律

- 仓库内**禁止**出现：密钥/凭证、个人绝对路径（如用户主目录等本机具体路径）——**唯一例外 `local/`**（§1）；
  文档引用外部项目写"项目名 + 路径见 local/paths.md"，不写绝对路径。
- 根目录只放本规范 §1 列出的文件；新增根文件须先修订本规范。
- 根 `README.md`：**访客入口**，只住访客内容——是什么/亮点/安装/用法入口/「更多文档」分区表；
  状态、看板、待决策等过程内容一律不进 README（待决策走 roadmap backlog 与决策日志）。
  README **仅在重大变更（定位/架构/重要能力增删）或与实现明显不符时修订**，
  日常迭代只进 CHANGELOG 与 roadmap。T1 单语维护；双语化属发布级（T3）——两份内容保持一致、头部互挂语言切换链接。
- 根 `AGENTS.md`：**薄索引入口**（导航 + 一轮工作流程），禁止记录状态/进度/阶段指针；AI 的"当前状态"唯一来源是 `.agents/CONTEXT.md`。
- 构建产物目录一律不入库（名称在 `.gitignore` 回填）；临时产物统一放 `tmp/`（§1）。

## 5. 受众分离（主文档第一原理）

文档按**受众**分两层，互不混装——开源/推远端时，访客浏览 docs/ 第一眼看到的是产品文档，不是开发过程：

| 层 | 位置 | 受众 | 内容 |
|---|---|---|---|
| 对外正文 | docs/ 直属分区 + 导航层 | 访客（用产品的人 / 读源码的人） | start（安装/上手）/ guides（一页一能力）/ reference（精确事实）/ internals·architecture（原理与贡献）；glossary / 文档地图 |
| 开发过程 | docs/design/（**必须有区入口 README**） | 协作者（人与 AI） | roadmap（看板/决策/风险）、standards（做事规则）；T2 起 adr / research / phase-N 设计稿与报告 |

- **README 只住访客内容**（§4）；协作者入口是根 `AGENTS.md`，访客入口是根 `README.md`。
- **README「更多文档」分区表是文档体系唯一入口清单**：新增/删除分区必须同步登记该表
  （与 docs/AGENTS.md 分区表、docs/README.md 文档地图——T2 起三处同步）。
- **对外文档渐进式产出**：初始化不预建任何对外分区骨架；随软件进度按里程碑建立——
  有可安装的产物才建 start/，有第一个值得讲的功能才建 guides/ 一页，有命令/配置面才建 reference/，
  架构成形才落 architecture/internals。空壳分区比没有分区更糟——宁可小而真；
  对外文档增删随里程碑在 CHANGELOG 登记。
- 判据：描述"系统是什么/怎么用"→ docs/ 直属；记录"我们怎么走到这里"→ docs/design/。

## 6. 文档元数据（披露协议）

- 每篇文档带一个机器可读摘要，按层选用形态（职责相同）：
  - 过程区（docs/design/）：头部行 `- 何时读：【什么情况下需要打开本篇，一句话】`；
  - 对外正文（docs/ 直属）：frontmatter `description`（四件套 title/nav_title/description/order）。
- 三层披露：根 AGENTS.md 索引（意图路由，第一层）→ 文档元数据（第二层）→ 章节锚点深链（第三层）。
- **对外文档格式唯一来源是 `features/docs/` 模板包**（复制→填空，不自创结构；渐进接入说明见其 INSTALL.md）。
- 预算管"加载的单元要小"（standards/04），元数据管"只加载需要的单元"——两面合起来才是完整的 token 经济。
