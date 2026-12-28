# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Phase-28 多格式内容查看规划定稿（方案 / 设计稿 / ADR-0025），未实现** · 分支 `main`
- 下一轮首项：**实现 Phase-28 首项 Q-227**（格式类别模型 + 多格式扫描/目录/过滤/侧栏/宫格/列表场景 + 设置 › 显示弹窗），按 `docs/design/specs/phase-28/00-multi-format-viewing.md` 与 `docs/design/plans/phase-28-multi-format-viewing.md`（A1~A12 验收场景）；随后 Q-228 文本/代码只读查看器、Q-229 图片只读查看器。
  本轮规划文档提交仅本地，**未推送**；push / 发布须所有者明确要求。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布（[Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)）。
- **Phase-28 多格式内容查看已立项（2026-12-28，规划定稿未实现）**：所有者五项确认——① 首轮开放文本类 + 图片类，PDF 拆下一轮；② 文本/代码只读查看器；③ 图片卡显示图片缩略图，文本/代码用类型占位卡；④ 新格式默认不勾选（全新与旧配置都只默认 `.md`）；⑤ 设置 › 显示按类别（文档类/代码类/图片类）勾选。
  - 关键口径：`ContentFormat = { Md, Txt, Code, Image }`（配置值 `md`/`txt`/`code`/`image`），扩展名表与 `of_path` 单一真源在 `aimio-config`，`file_kind` 只管图标；未开放格式（bmp/ico/avif/tiff/heic、mdx、音视频、压缩包等）不扫描不显示；`dir_view` 节点版本 4→5；非 Markdown 一律只读查看器（`Document::Viewer` + `app.viewer`），不 dirty/不保存/不翻译/不编辑，菜单/快捷键/大纲/状态栏按只读谓词门控；文本查看器复用源码编辑器 `readonly` 路径（行号/等宽/软折行/高亮/查找/复制）；图片查看器复用 `aimio-markdown::media::image` 解码/GIF/SVG 与 lightbox 交互先例；不新增 crate、不新增依赖。
- Phase-27、Q-226 均已验收封存（2026-12-28；细节见 CHANGELOG / roadmap）；Q-224、Q-223 已验收封存；v0.1.1 已发布。

## 自验（2026-12-28，Phase-28 规划，证据分级）

- **passed**：`scripts/check-size`、`scripts/check-secrets`（文档改动后复跑结果见下）。
- **not run**：代码门禁（fmt/clippy/test——本轮只改文档、未动代码）；实现与实测；`git push`（须所有者明确要求）。
- **failed**：无。

## 风险 / 待留意

- 本轮规划与 ADR 提交仅本地，**未推送**；建分支、push、发布须所有者明确要求。
- 实施 Q-227 前先读设计稿 D1~D9 与 ADR-0025；扫描口径放宽会触碰既有 md 测试断言（先按新口径改断言并保留 md 回归）；`dir_view` 旧缓存靠 `NODE_VERSION` 5 作废。
- 未开放图片（bmp/ico/avif/tiff/heic）不在图片类，勿误开；图片缩略图必须后台解码、限可见行 + 下一行、按代次失效。
- 只读门控要集中到谓词（避免漏掉保存/翻译/布局/快捷键入口），用行为测试锁。
- Q-226 已封存口径仍有效：代码家族顶栏常态无底色、悬停 `code_pill_hover`；分隔线只用 `code_border`；横滚容器按 `layout-standards.md` §4；`media_card.rs` 贴近 600 行后续扩展先拆。
- cpui 快照补丁累计 13 文件/两组（焦点环宽度 + 运行时换字体），升级上游按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放并跑门禁。
- 既有教训：P-072（拆函数同步算体量/守卫）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、P-074（代理下 GitHub API 匿名限流）。
- check-size 常驻提醒：briefs(82>30)、tmp(>20)、活文档（既有软上限提醒）。
