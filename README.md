# LoomMD

**把外文 Markdown 文档翻译成中文来读的桌面阅读编辑器——逐段对照，译文不覆盖原文。**

> **当前状态：方案设计阶段，尚无可运行产物。** 首批任务与里程碑见
> [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md) §1。

更新日志：[CHANGELOG.md](CHANGELOG.md) · 许可证：[LICENSE](LICENSE)

## 亮点

- **逐段对照阅读**：每段原文下紧跟译文，视图可在「对照 / 仅译文 / 仅原文」之间切换——既能沉浸读中文，也能随时核对原文。
- **译文不伤原文**：译文按块内容哈希缓存，同一段不重复翻译（省 token）；可导出独立的中文 MD；原文始终是唯一真源，译文永不写回。
- **轻量原生**：Rust + GPUI（gpui-kit 组件库），GPU 加速原生绘制，无 Electron、无 WebView；中文排版、输入法、无障碍开箱可用。

## 安装

<!-- 三步以内跑起来：获取 → 安装 → 最小验证。受阻情况链进文档，不在这里展开 -->

1. 克隆本仓库（需要 Rust stable；`rust-toolchain.toml` 会自动选用工具链）
2. `cargo build --release`
3. `cargo run --release` —— 正常退出即安装成功（图形窗口随 Q-005 落地；打开文档从 Q-005 起支持）

## 使用

<!-- 最短上手路径：一个最小可用示例或入口命令；完整用法链进文档 -->

> 项目处于骨架阶段（Q-001 完成）：图形界面尚未落地，以下为目标用法，随 Q-005 起逐项可用。

```bash
cargo run --release -- <文档.md>     # 打开一个 Markdown 文档
cargo run --release -- <目录>        # 打开目录（文件树）
```

打开文档后：左侧编辑源码、右侧实时预览；点「翻译全文」后每段原文下出现译文；
视图可切换「对照 / 仅译文 / 仅原文」；译文可导出为 `<文档>.zh.md`。
翻译引擎在设置页配置（OpenAI 兼容接口，可填 DeepSeek / 通义 / Kimi / 本地 Ollama 的地址与密钥）。

## 更多文档

<!-- README 的「更多文档」表是文档体系唯一入口清单（standards/01 §5）：
     每新增一个文档分区/文档组，必须在此登记一行；删除分区同步移除。 -->

| 分区 | 内容 |
|---|---|
| 路线图与任务看板 | [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md) |
| 做事规则（规范） | [docs/design/standards/](docs/design/standards/00-lite-governance.md) |
| 方案设计 | [docs/design/plans/](docs/design/plans/) |
| 界面清单与完成度 | [docs/design/ui/pages.md](docs/design/ui/pages.md) |

> T1 阶段 docs/ 下只有 `design/`（开发过程区，协作者受众）。对外文档**随软件进度渐进产出、不预建骨架**：
> 有可安装的产物建 start/，有第一个值得讲的功能建 guides/，有命令/配置面建 reference/，架构成形建
> internals/architecture——按 standards/01 §5 建立并登记进本表；空壳分区比没有分区更糟，宁可小而真。

## 许可证

未定 —— 当前**保留所有权利**（见 [LICENSE](LICENSE)；对外发布前拍板，开源永远是显式决策）。
