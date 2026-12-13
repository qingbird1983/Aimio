# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**全仓健康审计 + 修复批次 Q-079~Q-084**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 的 UI 功能面已落地,处于**所有者实机验收**
  阶段(清单 `docs/design/specs/phase-1/acceptance.md`);本轮插入审计修复批次,验收动作仍待所有者执行。
- **全仓审计**(2026-12-13,`docs/design/research/07-ponytail-audit-2026-12-13.md`):7 项发现
  (1 must / 4 should / 2 nice),门禁证据 fmt / clippy / 约 190 测试 / check-size / check-secrets 全绿;
  发现 7(aimio-update 未接线)裁决随 M6,不单独行动。
- **修复批次已完成并结单**(Q-079~Q-084,共 6 项,详见 CHANGELOG「Fixed」):
  1. 清除译文缓存递归进 `cache/translation/`(原来一个都删不到——测试绿功能坏的盲区);
  2. 翻译完成回填局部化(`render_blocks_for_key` partial 改 `Option`;`on_unit_done` 只重渲染命中块);
  3. Q-076 迁移裁决:不做迁移、删假注释(本机核实 cache 根无散落文件;决策日志 2026-12-13);
  4. `write_atomic` 归一(translate → config 新增内部依赖,删 33 行拷贝);
  5. 工作区扫描 5 万条目封顶 + 工作区根行「(已截断)」提示(`Text::ScanTruncated` 中英文已加);
  6. models.dev 目录流式限量读(超 8MB 即断)。
- **门禁全绿**:fmt / clippy --all-targets -D warnings / test --locked(约 245 例,含新增 4 例:
  clear_cache 真实布局、partial-none 按缓存渲染、扫描预算 ×2)/ check-size / check-secrets。
  **mock 翻译闭环离屏验证过**:`shot --page document+translate-run` 截图确认按块回填正常
  (tmp/shots/audit-fix-translate-run.png)。真实网络端到端仍属验收清单事项。
- 版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- 审计报告落盘 `research/07`(只读审查,不改码),按「出错代价」排序 7 项发现,编号可认领。
- 看板建 Q-079~Q-084 六行(目标 / 交付形态 / 自验),全部修完结单。
- 复现测试先行:clear_cache 用真实布局(Q-076 后)复现失效再修——原测试建的是旧布局直接子文件,
  是「测试绿、功能坏」的实例,教训已沉淀 [pitfalls/P-004](.agents/pitfalls/P-004-改数据布局时测试仍用旧布局造数据,功能坏了测试还绿.md)。
- CHANGELOG「Fixed」补审计修复批次整段;roadmap §4 决策日志加 Q-076 不迁移一行。

## 下一步(下会话从这里开工)

1. **宫格卡片精修**(页面精修的最后一块;图标/字体/行距/按钮已统一)。
2. **等所有者按验收清单实机过一遍**(§8 性能项已换基准 + 手感),失败项开 Q 行修。
   顺手验本轮两项:设置›翻译「清除译文缓存」后重开文档应回到未译;加一个大盘工作区看截断提示。
3. **Phase-1 收尾报告**:`docs/design/specs/phase-1/report.md`,验收通过后按模板写。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:验收清单全部 ☐ 项(网络测试连接 / 拉取模型 / 更新目录、另存为 / 导出到、
  录制键位即时生效、翻译选区端到端、目录滚轮跟随、长文档滚动与跳转手感、**重启后的恢复**
  与**添加文件夹的对话框外观**)。本轮修复的真实网络行为(清除缓存/扫描截断)也在其中。
- 审计发现 7:`aimio-update` 未接线 + `image_agent` 零消费者——**有意随 M6**,不是遗漏;
  接线或删除跟随发布阶段排期。
- 翻译链路已按原版逐项审计(`research/06`);未接线:分屏滚动同步(设置项在、行为未接,backlog)、
  译文视图滚动时的目录高亮。
- cpui 本机有 5 个本地补丁(`ca4adc6` More 三点、`5fcb2b6` 界面文字取色、`3c8d4cb` 图标/行取色、
  `27dfec8` 文件夹 IFileDialog、`6af22bf` 程序化打开上下文菜单),升级 cpui 时要重放;记录在 research/02 §5。
- 窗口化残留:拖滚动条一次到底可能需要二次(未测块用估计,真实内容更高约 20%);首次滚过未测区域
  时滚动条长度会轻微变化;跳转首帧可能有一次微调。
- 译文视图已用 cpui `ui.list` 逐行虚拟化;原文预览与译文视图的滚动互不同步。
- 目录面板 docked 形态需 ≥1660 宽窗口;models.dev 目录首次为空;更多菜单页宽二级是文字行
  (cpui submenu 只能放菜单行);关于页的更新检查 / 下载 / 安装待 `aimio-update` 接入;
  预览的 SVG / 远程图片需要产品级网络策略(红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(见 roadmap backlog 🚫 行);理由与替代方案在 research/05。
- 不做:Q-076 旧缓存布局迁移(决策日志 2026-12-13);`cache/` 根散落文件由清除缓存兼容清理。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **测试跟上布局迁移**:clear_cache 的旧测试用旧布局造数据,功能换了布局它照样绿——改布局时
  必须同步改测试的数据构造(P-004)。
- **cpui `ui.animate` 的时长按数值跨度缩放**:只喂 0..1 进度再乘目标值;喂像素值会把 0.12s
  放大成几十秒(目录面板曾因此展开要几秒)。
- **译文视图自带滚动**:`translate_view` 用 `ui.list` 自己滚,不要包 `ui.scroll`;原文预览相反
  (`ui.scroll` + 窗口化)。
- **滚动跟随靠 `visible_blocks`**:新增滚动入口要同步写,否则「只译首屏」。
- **`ui.list` 的行容器是 row**:一行放多块先包 `column().w_fill()`。
- **局部回填口径(Q-080 后)**:完成/取消路径走 `render_blocks_for_key(key, None)`(按缓存渲染,
  取消段回落「未译」);流式刷新传 `Some(text)`;`finish_translation` 保留一次全量 rebuild 兜底。
  新增回填入口别再调 `rebuild_translation_rows`(全量,O(段×全文档))。
- **全局消息位置**:`App::ui` 每帧 `set_toast_position(BottomCenter)`;消息只走 cpui toast。
- **动效唯一入口 `motion.rs`**:展开/收起一律 `motion::fold`;禁直接 `ui.animate`。
- **窗口化与 spacer**:块间距只计一次(pb 在块内,不要再加 gap);首帧 rect.h 为 0 要一两帧校准。
- **cpui 无帧耗时**:性能结论以 `examples/perf.rs` 离屏数据为准,注明「应用层,不含呈现」。
- **cpui 对话框固定宽**;`menu_item` 点击会关掉整个 popover(要留在面板里用 `ui.submenu`);
  `text_input`/`switch` 无可访问名,`segmented` 项是 `RadioButton`。
- **快捷键录制**:录制中跳过 `handle_actions`;`ui.set_keymap` 立即生效。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --scroll x,dy --wait-ms 500 --hover x,y --out tmp/shots/x.png`;页面
  `empty/document/preview/settings[/分区]/gallery`,后缀 `+translation/+both/+full/+status/+translate-run`。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
