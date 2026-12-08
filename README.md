# Aimio（艾米欧）

> 读音：/eɪˈmiːəʊ/ ｜ 中文名：艾米欧

**把外文 Markdown 文档翻译成中文来读的桌面阅读编辑器——逐段对照，译文不覆盖原文。**

> **当前状态：可运行的 MVP（Windows 优先）。** 打开 / 编辑 / 预览、翻译与逐段对照、导出译文、保存、
> 文件夹侧栏与多文档切换、文档库宫格均已可用；已知不足与后续计划见 [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)。

更新日志：[CHANGELOG.md](CHANGELOG.md) · 许可证：[LICENSE](LICENSE)

## 亮点

- **逐段对照阅读**：每段原文下紧跟译文，右栏可在「预览 / 逐段对照 / 仅译文 / 仅原文」之间切换——既能沉浸读中文，也能随时核对原文。
- **译文不伤原文**：译文按块内容哈希缓存，同一段不重复翻译（省 token）；可导出独立的中文 MD；翻译与导出绝不改动原文，只有你按「保存」才会写回打开的那个文件。
- **轻量原生**：Rust + GPUI（gpui-kit 组件库），GPU 加速原生绘制，无 Electron、无 WebView；中文排版、输入法、无障碍开箱可用。

## 安装

<!-- 三步以内跑起来：获取 → 安装 → 最小验证。受阻情况链进文档，不在这里展开 -->

1. 克隆本仓库（需要 Rust stable；`rust-toolchain.toml` 会自动选用工具链）
2. `cargo build --release` —— 内存吃紧的机器改用 `RUSTC_WRAPPER= cargo build --release -j 2`
3. `cargo xtask samples` 生成样例文档，再 `cargo run --release -- tmp/samples/sample.md` —— 窗口打开并渲染出文档即安装成功

## 使用

<!-- 最短上手路径：一个最小可用示例或入口命令；完整用法链进文档 -->

```bash
cargo run --release -- <文档.md>                    # 打开一个 Markdown 文档
cargo run --release -- <文件夹>                     # 打开一个文件夹：左侧列出其中的 Markdown 文件
cargo run --release -- <文档.md> --mock-translator  # 没有 API key 时用内置演示引擎走通翻译流程
```

打开文档后：

- 左侧是文件夹侧栏：点「添加文件夹」（或 `Ctrl+Shift+O`）选一个目录，树里列出其中的 Markdown 文件与子目录，
  可逐级展开；点文件即切换到那篇文档（有未保存改动会先问一句，翻译进行中会自动中断）。
  点工作区名称进入文档库宫格：文档是带真实缩略图的卡片，文件夹卡进子目录，顶栏面包屑返回；
  文档页顶栏的宫格图标与宫格页右上角的文档图标可来回切换。
  `Ctrl+]` 或侧栏顶部按钮可收起侧栏。不带参数启动时按配置里的「启动时打开」回到上次的文档。
- 中间编辑源码、右侧实时预览；顶栏「翻译全文」逐段翻译并在状态栏显示进度，可随时「中断翻译」，已译段落保留。
- 右栏可在「预览 / 逐段对照 / 仅译文 / 仅原文」间切换；逐段对照里每段原文下紧跟译文，未译段落可点「翻译此段」。
- 「导出译文」写出 `<文档>.zh.md`（按「仅译文」视图导出，未译段落保留原文），译文缓存存在同目录的 `<文档>.zh.cache.json`；翻译与导出都不会改动原文。
- 改了文档按 `Ctrl+S` 或点「保存」写回原文件；有未保存改动时关窗口会先问一句。
- 顶栏可一键切换明暗主题与性能 HUD。

翻译引擎走 OpenAI 兼容接口（DeepSeek / 通义 / Kimi / 本地 Ollama 等），在配置文件里填
`base_url` / `model` / `api_key`（Windows 为 `%APPDATA%\Aimio\config.json`，
其他平台在 `$XDG_CONFIG_HOME/aimio/` 或 `~/.config/aimio/` 下）：

```json
{
  "version": 1,
  "theme": "light",
  "language": "zh-CN",
  "provider": {
    "base_url": "https://api.deepseek.com",
    "model": "deepseek-flash",
    "api_key": "<你的 API key>"
  }
}
```

也可以改用环境变量 `AIMIO_BASE_URL` / `AIMIO_MODEL` / `AIMIO_API_KEY`（优先于配置文件）；
未配置时翻译入口是灰的、状态栏会提示怎么配。DeepSeek 的 `base_url` 不要加 `/v1`；模型默认开启思考模式，
翻译用不上，可在 `provider` 里加 `"disable_reasoning": true` 关掉。界面语言由 `language`
（`zh-CN` / `en-US`）决定。侧栏添加的文件夹与最近打开的文档记录在同一份配置文件的
`workspaces` / `recent` / `startup` 字段里（`startup` 取 `last_document` / `last_workspace` / `empty`）。

## 更多文档

<!-- README 的「更多文档」表是文档体系唯一入口清单（standards/01 §5）：
     每新增一个文档分区/文档组，必须在此登记一行；删除分区同步移除。 -->

| 分区 | 内容 |
|---|---|
| 文档地图 | [docs/README.md](docs/README.md)（从这里进入全部文档） |
| 架构设计 | [docs/architecture/](docs/architecture/)——系统是什么样、关键约束（对外直属） |
| 调研沉淀 | [docs/design/research/](docs/design/research/)——事实与数据，决策的依据 |
| 决策记录（ADR） | [docs/design/adr/](docs/design/adr/README.md)——为什么这么做（INDEX 见 `adr/README.md`） |
| 路线图与看板 | [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)（协作者入口） |
| 仓库规范 | [docs/design/standards/](docs/design/standards/00-governance-index.md)——怎么做事的规则（00~10） |
| 方案设计 | [docs/design/plans/](docs/design/plans/)——阶段实施计划与范围合同 |
| 界面清单与视觉基准 | [docs/design/ui/pages.md](docs/design/ui/pages.md) · [visual-baseline.md](docs/design/ui/visual-baseline.md) |
| 术语表 | [docs/glossary.md](docs/glossary.md) |

> 开发过程区在 `docs/design/`（看板 / 规范 / ADR / 调研 / 阶段设计稿，协作者受众）。对外正文分区
> （`start/` · `guides/` · `reference/` · `internals/`）随软件进度渐进产出并登记进本表，不预建空壳骨架
> （[standards/01 §5](docs/design/standards/01-repo-structure.md)）。

## 许可证

未定 —— 当前**保留所有权利**（见 [LICENSE](LICENSE)；对外发布前拍板，开源永远是显式决策）。
