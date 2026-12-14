# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-14(会话主题:**审计 08 修复收口——Q-090~Q-097、Q-099 完成,Q-098 顺延**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 UI 功能面已落地(Q-085~Q-089 宫格精修
  b2edf7e),处于**所有者实机验收**阶段(清单 `docs/design/specs/phase-1/acceptance.md`)。
- **宫格手感实机验收已通过(2026-12-14 所有者口头确认)**:转场动效有效、弹簧回弹可见、
  弹簧参数定格(a6accb7);验收清单 §6 各项留 ☐ 不代勾。
- **全仓健康审计 08 修复完成,所有者实机验收通过(2026-12-14)**(报告
  [research/08](docs/design/research/08-ponytail-audit-2026-12-14.md)):
  - **Q-090~Q-092** 必修:配置立即重建 provider/作用域;Windows 链接去 shell + 协议白名单;
    查找命中按内容快照重算、切文档清空。
  - **Q-093**:另存为切新缓存/图片基准/最近/选中;服务商保存不再自动追加「 2」。
  - **Q-094**:译文缓存 2s 节流(停止/末批立即写);解析/扫描单在途 + pending 补跑。
  - **Q-095**:宫格不再深拷贝整棵树;卡片缓存 1s;只声明可见行 + 空行占位。
  - **Q-096**:图片解码 32 条 / 64MB 双上限 + 文档目录变化清空。
  - **Q-097**:Windows 单实例命名互斥,第二实例提示后退出。
  - **Q-099**:扫描截断精确判定;译文行解析缓存;宽度常量取自 config / 删 `set_fallback_scope`;
    关窗覆盖挂起切换。
  - **Q-098 顺延**:CI 与更新源等远端仓库、cpui 获取方式、发布仓库地址确认。
- 测试:`cargo test --workspace --locked` 全绿(约 270 例;app 53 + 布局 26);
  fmt / clippy / check-size / check-secrets 全绿(check-size 仅 briefs 旧提醒)。
- 回归基线:Phase-1 验收修复链已全部提交(振荡/转场/快门/阻尼 24193e4、2635320、a6accb7)。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- 按 ponytail-audit 方法通读逻辑层与全部写路径,产出 16 条带文件行号、具体案例与最小修法的发现。
- 报告落盘 research/08;research 入口与设计区索引已登记;看板建 Q-090~Q-099。
- 修完三条必修:Q-090 provider/作用域随配置重建、Q-091 链接去 shell、Q-092 查找命中重算。
- 收完 Q-093~Q-097、Q-099:另存为/命名、缓存节流/线程、宫格窗口化、图片缓存、单实例、
  四个小项;app 单测 45→53,门禁全绿。
- 所有者实机验收通过(2026-12-14);转场测试并行竞争沉淀 P-010。
- CONTEXT 重写为本轮交接(本卡)。

## 下一步(下会话从这里开工)

1. **审计 08 修复批次已验收通过**;后续回归按 research/08 的复验点重跑(设置即生效 / 外链 /
   替换后再替换 / 另存为 / 双实例 / 宫格大目录 / 长文档落盘与帧时)。
2. **Q-098 等所有者给条件**:远端仓库与 cpui 获取方式、Aimio-MD 发布仓库地址;
   条件未定前不动 CI/更新源,避免猜错的地址。
3. Phase-1 验收清单继续(environment / 窗口壳 / 文档 / 布局 / 目录 / 翻译 / 设置 / 性能 /
   快捷键 / 收尾);验收通过后写 phase-1 report。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **Q-098 外部条件**:CI 现为 ubuntu + `F:/` cpui 路径,必红;更新源仍是原项目
  `qingbird1983/Aimio`。两者都等远端/仓库地址确认后再改。
- **aimio-update 未接线 + `image_agent` 零消费者**——随 M6(roadmap backlog 已登记)。
- **cpui 的 ui.image 在真实 App 转场帧不渲染**机制未定位(已用 custom_area 绕过);
  Switch 场景侧栏树行 press 不可达,硬切。
- 翻译链路:分屏滚动同步(backlog)、译文视图滚动时的目录高亮。
- 目录面板 docked 需 ≥1660 宽;models.dev 目录首次为空;预览 SVG / 远程图片需产品级网络策略。
- 实机日志取证流程(P-008):debug_log 尚无进程标记;复现前先删旧日志。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,
  不进仓库);解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(roadmap backlog 🚫);Q-076 旧缓存布局迁移(决策日志 2026-12-13)。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **审计 08 报告 = 本轮发现唯一真源**:修哪条先读 research/08 对应段落;看板 Q 行只写状态,
  不复述案例与修法。
- **验证路径 ≠ 运行路径(P-009)**:设置页「测试连接」成功不代表 `App.provider` 已替换;
  配置写回必须走 `refresh_translation_engine`。
- **并行测试共享 static(P-010)**:转场快照是进程级 `SNAPSHOT`,转场测试已用
  `TRANSITION_LOCK` 串行;新增触碰全局状态的测试同样要串行。
- **provider 随配置重建**:`config_store::save_config` 会调 `refresh_translation_engine`;
  新增加写配置的路径别绕过它,否则设置又要重启才生效。
- **链接打开禁止回 shell**:`openable_link` 只放行 http/https/mailto,Windows 走
  `rundll32.exe url.dll,FileProtocolHandler`;`cmd /c start` 会被 `&` 注入。
- **查找命中靠 `FindState.snapshot`**:内容一变就重算;`switch_to`/`clear_document`
  必须 `reset_matches()`。替换后不要再使用旧字节范围。
- **缓存落盘有 2s 节流**:停止 / 末批 / 切文档 / 关窗 / 导出必须立即写;
  改 `finish_translation` 时保留 `should_flush_cache` 的语义。
- **解析 / 扫描单在途**:在途时只置 `parse_pending` / `scan_pending`,**不要覆盖 rx**;
  落地后按最新 source / 工作区补跑一次。
- **宫格行窗口化**:依赖上一帧 `gallery_scroll` 与 `row_stride`(行高 + gap);
  改网格尺寸要同步顶 / 底空行占位,否则最后一行滚不到。
- **弹簧手感参数唯一真源 = gallery-cards §5.1**(2026-12-14 阻尼校准后):调手感先改表
  再改 `motion.rs` 常量;守门测试锁「回落过冲 < -0.15」。姿态提取**不 clamp**,仅 alpha clamp。
- **诊断日志共用坑(P-008)**:`%TEMP%\aimio-md-debug.log` 实机与测试都写;分析前核对来源;
  复现前先删旧文件。
- **「实机行为与 harness 结论矛盾」两个方向都要查**(P-007):构建新鲜度(入口薄壳包名 =
  `aimio`,`-p aimio-md` 不产 exe)+ 悬停/姿态类断帧流。
- **宫格数值唯一真源 = gallery-cards.md**;主参考 plinth、原版交叉验证,分歧裁决看 §11。
- **转场快照 = 窄状态克隆 + clone 读槽**(P-006);转场层绘制 = custom_area + App::paint;
  主区背景层也在 render_over 里铺。
- **scroll 声明期 available_width 回退窗口宽**(P-005):网格体宽 = window_size − 侧栏。
- **测试跟上布局迁移**(P-004):布局锁定测试锁 gallery-cards §1 规格。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割;禁 tokio。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot 自检与页面后缀见 README/CONTEXT 历史;转场动画要 press-held 只能用 harness。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
