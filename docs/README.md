# Aimio-MD 文档地图

从这里进入全部文档。过程区在 `docs/design/`(协作者受众);对外正文分区随软件进度
渐进产出并登记进根 README,不预建空壳骨架。

| 分区 | 内容 |
|---|---|
| 架构 | [architecture/overview.md](architecture/overview.md)——系统分层、crate 依赖、GPUI→cpui 映射 |
| 路线图与看板 | [design/roadmap/00-roadmap.md](design/roadmap/00-roadmap.md)(里程碑与验收清单) |
| 决策记录(ADR) | [design/adr/README.md](design/adr/README.md)——为什么这么做 |
| 界面清单与视觉基准 | [design/ui/pages.md](design/ui/pages.md) · [design/ui/visual-baseline.md](design/ui/visual-baseline.md) |
| 术语表 | [glossary.md](glossary.md) |

## 与原 Aimio 文档的关系

逻辑层的详细设计(翻译单元粒度、缓存格式、配置迁移链、provider 协议)以原工程
`docs/design/adr/` 为准,本仓库只记录**差异决策**(换栈、身份隔离、渲染降级)。
