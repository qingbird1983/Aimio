# 术语表

- 状态：定稿
- 日期：2026-12-08
- 关联：[docs/README.md](README.md) · [standards/06 §4](design/standards/06-documentation.md)
- 何时读：阅读进度报告、更新日志或设计文档时遇到不熟悉的项目专有词

> 面向非技术读者。文档中首次出现的项目专有术语登记在此；按主题分组，只用日常语言解释。

| 术语 | 英文/别名 | 通俗解释 |
|---|---|---|
| 看板 | roadmap board | 记录每个任务或阶段做到哪了的唯一表格，位于 `docs/design/roadmap/00-roadmap.md` |
| ADR | Architecture Decision Record | "决策记录"——把一次重大且难逆转的技术或产品选择写成一篇短文，编号保存、只增不改 |
| 工作单元（双轨） | Phase / Q | 架构级或高风险变更走 Phase 轨（合同 + 设计稿 + 进度报告），常规迭代走 Q 轨（看板建行即任务单） |
| 完成度分级（L0~L3） | UI completion level | 界面交付四档：L0 骨架、L1 可用、L2 精修、L3 发布（需所有者目测通过，见 `standards/10`） |
| 工作区 | workspace | 用户在侧栏手动添加的本地文件夹，Aimio 只列出其中的 Markdown 文件与子目录 |
| 宫格视图 | gallery view | 把文件夹里的 Markdown 文档画成带真实内容缩略图的卡片网格，用于浏览目录 |
| 逐段对照 | bilingual / interleaved view | 在阅读区里把每段原文和中文译文紧挨着交替排布，方便边读中文边核对原文 |
| 译文缓存与作用域 | translation cache / scope | 把已翻译的段落按「原文内容指纹 + 翻译来源（模型/免费源/提示词版本）」存到本地用户目录，换模型不串味、重开文档不重复花钱 |
| 窗口化翻译 | windowed translation | 打开长文档点翻译时，只先翻译当前屏幕看得到的段落和前后各一段，往下滚动再接着译，避免一次译几千段 |
| 模型基座与功能配置 | provider base / feature config | 「模型」页只管有哪些可用模型与密钥；「翻译」页独立选择用免费翻译源还是某个模型及是否关闭思考，互不污染 |
| 视觉基准 | visual baseline | 字体、字号、字重、圆角、配色与图表渲染的统一对照标准，改界面前必须核对 |
| 原子写 | atomic write | 保存文件时先写进临时文件、确认落盘后再一次性替换原文件，防止写一半崩溃导致原文件损坏 |
