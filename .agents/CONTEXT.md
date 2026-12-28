# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Q-226 代码块与 Mermaid 卡片外观与交互统一（方案评审）** · 分支 `main`
- 下一轮首项：**Q-226 方案已起草、待所有者确认后实现**（方案 `docs/design/plans/q-226-code-block-mermaid-chrome.md`，评审中，§7 开放问题待确认）；本轮仅文档改动，未改代码、未推送。
  如所有者要求后续：确认 §7 后按方案实现；或处理 roadmap §3.1 剩余 17 个 200~299 函数清理、`git push` / 发版。
  所有者已验收 Phase-27（2026-12-28）；验收后安装版已重建 `dist\aimio-0.1.1-setup.exe` 8,490,647 B（0.1.1 未升）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（本轮未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布（[Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)）。
- **Phase-27 已验收封存（2026-12-28 所有者实机验收通过）**：方案 `docs/design/plans/phase-27-document-appearance-prefs.md` §5 A1–A11 全勾，详情见 CHANGELOG 与 roadmap §1.1/§4。
  - Q-225-A：配置 `FORMAT_VERSION` 8（旧 `split`/`16`/`1.625` 迁到 `preview`/`15`/`1.4`，其它值保留）；`DefaultLayout::Edit` + 默认 `Preview`；字号/行距/段落间距档位与自定义 `− 数值 +`；缩放基准 `z = 字号/15`；段落间距入核心缓存键；代码默认 13/20/字重350（行内代码 0.875×正文）；设置页顺序确认版；zh/en 文案。
  - Q-225-B：文档/代码字体下拉（后台预扫 `installed_fonts()`、加载态禁用、限高滚动+搜索、等宽排前标注、`FontSpec::check` 校验与行内提示、缺失回退跟随主题提示）；字体栈 `Custom(8)`/`Custom(9)`；核心 `FontRole::Ui`/`Source` 分流 chrome/源码框/公式文本/Mermaid 指标；`cpui` 快照最小桥接（`MAX_STACKS` 8→10、`Context`/`Ui::set_fonts` 帧末应用+repaint、runner 全窗口失效重绘、Harness 跟随、导出 `installed_fonts`），已记 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 与上游候选；`LayoutCache` 按 `FontSystem::revision()` 自动清缓存重排。
- 上轮已验收（本地提交 `551c315`，仅本地未推送；安装版构建已于 2026-12-28 11:25:22 重建后本轮再次覆盖为上述 8,490,647 B）：更新检测代理 403 修复、启动更新提示、ADR-0024 修订、P-074。
- Phase-26 收口：Q-223、Q-224 已验收封存；v0.1.1 含自 v0.1.0 以来各项（细节见 CHANGELOG / roadmap）。

## 自验（2026-12-28，Phase-27 验收后收尾，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo test --workspace --locked --offline --no-fail-fast`（0 failed / 115 组 ok）；`scripts/check-size`（通过；提醒：活文档 152>150 软上限、briefs 82>30、tmp>20）；`scripts/check-secrets`（通过）；`govern.py verify --project .`（通过）；所有者实机 A1–A11 验收通过；安装版重建：`cargo build --release -p aimio --locked --offline`（4m20s，`target\release\aimio.exe` 22,707,200 B @ 2026-12-28 15:55:20）→ `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe installer\aimio.iss`（4.41s）→ `dist\aimio-0.1.1-setup.exe` 8,490,647 B @ 15:55:33（版本 0.1.1 未升）。
- **not run**：截图走查 `shot`（本轮以所有者实机验收为准）；未推送、未发布新 Release。
- **failed**：无。

## 风险 / 待留意

- 本轮代码与文档改动已本地提交，**未推送**；如后续要发布，需所有者明确要求推送/打 tag。
- Phase-27 实现注意：`font_prefs.preload` 仅真实 `boot::run` 置位；`boot::offscreen`/测试默认不扫描（需要时注入 `catalog`）；文档/代码字体栈始终注册（未配置为空栈回退 UI/Mono）；`cpui-test` 默认 `Setup::new()` 无自定义栈，测试中代码文本按 cpui 规则回退 Ui（真实应用 `document_fonts_for` 含空栈，行为正常）；代码字重 350 本机 Cascadia Mono 可变轴生效，换 Consolas 为静态近似 400。
- cpui 快照补丁累计 13 文件/两组（焦点环宽度 + 运行时换字体），升级上游须按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放并跑门禁。
- 上轮保留教训：P-072（拆函数同步算体量/守卫）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、`ui::clipboard_text`、`background_pending()` 条件等待；check-size 常驻提醒 briefs(82>30)、tmp(>20)、活文档 152>150。
