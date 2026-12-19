# Aimio-MD

**把外文 Markdown 文档翻译成中文来读的桌面阅读编辑器——逐段对照,译文不覆盖原文。**

Aimio-MD 是 Aimio(GPUI 版 Markdown 翻译阅读编辑器;原工程路径见 local/paths.md,不入库)在 **cpui 0.4** 上的复刻实现:cpui 是 CPU 渲染的 immediate-mode Rust UI 框架,无 GPU、无 Electron、无 WebView。功能基线与逻辑层源自 Aimio v0.1.4;UI 层按 cpui 重写。

> 当前状态:Phase-1~10 已验收(含所见即所得编辑页与安装版 0.1.0,安装包见 `dist/`)。
> 已连通:打开/编辑/保存、源码 / 分栏 / 预览三布局与解锁所见即所得编辑页(富文档模型 + Markdown
> 往返、表格 / 代码 / 公式 / Mermaid / HTML / 图片源码框)、逐段对照翻译(含选区翻译)、文档库宫格与
> 缩略图、工作区侧栏树、设置七页、可录制快捷键与性能自检。进度见
> [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)(唯一看板)。

## 亮点

- **逐段对照翻译**:块级切分 + 内容哈希缓存,窗口化翻译(只译可见段)、N 路并发、流式回填、失败重试;
  内置免费翻译源(开箱即用)与 OpenAI 兼容大模型接口。
- **原文不可变**:译文只进对照视图与导出文件(`.zh.md`),原文仅由「保存」写回。
- **纯 Rust 桌面端**:CPU 渲染,无 Electron/WebView;配置与缓存集中在用户目录,与应用完全隔离。
- **按原版对齐的桌面 UI**:侧栏浮层与拖宽、宫格文档库、七页设置、源码 / 分栏 / 预览三布局、
  目录面板、可录制快捷键。

## 构建

```bash
cargo build --release
cargo run --release --bin aimio-md          # 演示翻译链路可加 --mock-translator
```

## 工程约定

见 [AGENTS.md](AGENTS.md):分层红线(cpui 只在 aimio-app、网络只在 translate/update、禁 tokio)、
单文件 ≤600 行、写盘全原子化、门禁清单、参考项目许可证边界。

## 更多文档

| 文档 | 内容 |
|---|---|
| [docs/README.md](docs/README.md) | 文档地图(全部文档的唯一入口清单) |
| [docs/architecture/overview.md](docs/architecture/overview.md) | 架构总览与分层约束 |
| [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md) | 进度看板(任务 / backlog / 决策 / 风险) |
| [docs/design/standards/00-governance-index.md](docs/design/standards/00-governance-index.md) | 治理规范索引(怎么做事) |
| [CHANGELOG.md](CHANGELOG.md) | 变更流水 |

## 许可证

未定 —— 当前**保留所有权利**(见 [LICENSE](LICENSE))。
