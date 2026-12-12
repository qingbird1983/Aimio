# Aimio-MD

**把外文 Markdown 文档翻译成中文来读的桌面阅读编辑器——逐段对照,译文不覆盖原文。**

Aimio-MD 是 [Aimio](../Aimio)(GPUI 版)在 **cpui 0.3** 上的复刻实现:cpui 是 CPU 渲染的
immediate-mode Rust UI 框架,无 GPU、无 Electron、无 WebView。功能基线与逻辑层源自
Aimio v0.1.4;UI 层按 cpui 重写。

> 当前状态:**M0~M6 里程碑全部落地(基础版)**——打开/编辑/保存、侧栏文件树、
> 逐段对照翻译(并发/流式/窗口化/缓存/导出/免费源/mock)、Markdown 基础渲染、
> 设置页、文档库宫格均可用;精修项(KaTeX/Mermaid/编辑器高亮/宫格快照)见
> [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)。

## 阶段路线

| 里程碑 | 内容 | 状态 |
|---|---|---|
| M0 | 骨架与逻辑层移植 | ✅ |
| M1 | 文档与文件(打开/保存/未保存确认/侧栏树/顶栏) | ✅ |
| M2 | 编辑器(textarea + 选区命令 + 查找替换) | ✅ |
| M3 | 翻译闭环(并发/流式/窗口化/缓存/导出/免费源/mock) | ✅ |
| M4 | Markdown 基础渲染 + 逐段对照视图 | ✅ |
| M5 | 设置页六分区 + provider 管理 | ✅ |
| M6 | 宫格与通知(基础版) | ✅ |

Markdown 渲染升级(KaTeX 公式 / Mermaid 图 / HTML 子集 / 自定义富编辑器)为后续阶段,
参考 plinth(Apache-2.0,可复制)与 Winc(GPL-3.0,只读借鉴,禁止复制)。

## 构建

```bash
cargo build --release
cargo run --release --bin aimio-md
```

## 工程约定

见 [AGENTS.md](AGENTS.md):分层红线(cpui 只在 aimio-app、网络只在 translate/update、
禁 tokio)、单文件 ≤600 行、写盘全原子化、门禁清单、参考项目许可证边界。

## 许可证

未定 —— 当前**保留所有权利**(见 [LICENSE](LICENSE))。
