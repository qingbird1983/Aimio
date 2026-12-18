# 设置 · 模型配置页精修规格（Q-108）

- 状态：草案（2026-12-14）
- 何时读：改「设置 › 模型」页、添加服务 / 编辑模型商对话框、翻译页「翻译源 / 模型商」
  下拉，或新增提供商品牌标识时。
- 参考实物：`briefs/444` 原项目截图（本地不入库）+ 原项目代码
  `F:\Warehouse\Aimio\crates\aimio-app\{src/provider_logo.rs, src/settings_models*, assets/provider-logos}`。
- 关联：[pages.md](pages.md)（设置页等级）、[icon-system.md](icon-system.md)（按钮盒）、
  [visual-baseline.md](visual-baseline.md)（视觉基准）。

## 1. 范围与目标

模型配置页按原项目实物重排，并把提供商彩色 logo 铺到所有出现提供商的位置：

| 位置 | 状态 |
|---|---|
| 设置 › 模型：服务列表 | 现在整页一张大卡 + 分隔线 → 改为**每服务一张卡**，带彩色 logo |
| 添加服务对话框 | 现在 2 列、无 logo → **3 列**、每卡 logo + 名称 + 基址 |
| 编辑模型商对话框 | 现在 512 宽单栏偏挤 → **960 宽**、标题行大 logo、两栏模型区 |
| 翻译页：翻译源（免费源）/ 模型商 | 现在原生 `select` 无图 → 自绘下拉，触发与选项都带 logo |

不做（本轮）：交互逻辑调整（模型参数 chips、测试连接流程、拉取模型细节）——布局对齐后
由所有者另行安排。

**字号口径**：本仓界面字号统一 13（`theme.font_size`，小字 `font_size_sm`），原项目
13/12/22 的层次在本仓用 13 / font_size_sm / font_size_heading 对齐，不硬编码原值。
间距、尺寸、对齐一律按本文像素表。

## 2. 资产与许可

- 来源：Simple Icons（**CC0 1.0**），原项目 `assets/provider-logos/*.svg` 为 `slug.svg` 未修改副本。
- 复制到 `crates/aimio-app/assets/provider-logos/`：21 个 SVG + `LICENSE.md`（原文保留）。
- 同时生成 `slug.png`（128×128、透明底、品牌原色）入库；cpui 没有 SVG 渲染，
  运行期用 `Bitmap::from_png` + `OnceLock` 缓存，PNG 只解码一次。
- 生成为一次性步骤（资产已入库后不再跑），命令记录在此：

```bash
# 任意临时目录（不入库）
npm i @resvg/resvg-js
node -e "const{Resvg}=require('@resvg/resvg-js');const fs=require('fs');const s='F:/Warehouse/Aimio/crates/aimio-app/assets/provider-logos';const d='crates/aimio-app/assets/provider-logos';for(const f of fs.readdirSync(s).filter(f=>f.endsWith('.svg'))){const r=new Resvg(fs.readFileSync(s+'/'+f,'utf8'),{fitTo:{mode:'width',value:128},background:'rgba(0,0,0,0)'});fs.writeFileSync(d+'/'+f.replace(/\.svg$/,'.png'),r.render().asPng())}"
```

- 21 个 slug：`alibabacloud anthropic baidu bytedance cloudflare deepseek google
  googlegemini meta microsoft minimax mistralai modelscope moonshotai nvidia ollama
  openai opencode openrouter perplexity qwen`。

## 3. 品牌识别（`settings/provider_logo.rs`）

逐条移植原项目 `provider_logo.rs`：

1. **匹配顺序**：名称 → 基址 → 首个模型 id；对每个值做小写包含匹配别名表。
2. **别名表**（左 = 匹配片段，右 = slug）：
   `anthropic/claude→anthropic`、`alibabacloud/aliyun/dashscope→alibabacloud`、
   `baidu/ernie/wenxin→baidu`、`bytedance/doubao/volcengine→bytedance`、
   `cloudflare→cloudflare`、`deepseek→deepseek`、`gemini→googlegemini`、`google→google`、
   `kimi/moonshot→moonshotai`、`meta/llama→meta`、`microsoft→microsoft`、`minimax→minimax`、
   `mistral→mistralai`、`modelscope→modelscope`、`nvidia→nvidia`、`ollama→ollama`、
   `openai/chatgpt→openai`、`opencode→opencode`、`openrouter→openrouter`、
   `perplexity→perplexity`、`qwen/tongyi→qwen`。
3. **找不到 slug → 首字块**（不猜 logo）：首个字母/数字大写，白字，字号 `size×0.5`、
   medium 字重，圆角 5。
4. **品牌色**（首字块底色，原 HSL 已折成 hex）：
   deepseek `#588FFD`、openai/chatgpt `#1A1A1A`、anthropic/claude `#333333`、
   qwen/aliyun/dashscope `#8D52E0`、minimax `#E43A72`、moonshot/kimi `#367EE2`、
   zhipu/glm/bigmodel `#3C57DD`、ollama `#404040`、其余 `#737373`。
5. **容器**：`size×size`，圆角 5，白底（`#FFFFFF` α0.94，明暗主题一致——原版如此，
   保证彩色标志在暗色下仍可读）；内部图像 `size×0.78` 居中。
6. **API**（组件层，跨页复用）：

```rust
pub(crate) fn show(ui: &mut Ui<'_>, name: &str, base_url: &str,
                   model_hint: Option<&str>, size: f32);
pub(crate) fn slug(name: &str, base_url: &str, model_hint: Option<&str>) -> Option<&'static str>;
```

7. 单测：别名表每个 slug 都能在资产表里找到；首字取字母/数字、空串回退 `?`；
   品牌色关键词命中。

## 4. 页面规格（像素）

坐标口径：`px` 为逻辑像素；所有行高/间距与本文一致，不许在调用处另估。

### 4.1 设置 › 模型：服务列表

| 元素 | 规格 |
|---|---|
| 页标题行 | 标题 `font_size_heading`（400/500 字重）；右侧「添加服务」primary `small` |
| 副标题 | `font_size_sm`、muted，左右内距 18、下距 4 |
| 列表 | 竖列 gap **8** |
| 服务卡 | 宽 fill、最小高 **62**、左右内距 **16**、竖向内距 0（内容居中）、圆角 16、1px 边框、底色 `background` |
| 卡内行 | 横向 gap **12**、items_center |
| logo | **24×24**（§3 容器规则） |
| 名称 / 副行 | 竖列 gap **2**；名称 `font_size`、medium；副行 `font_size_sm`、muted；两行均 truncate |
| 右侧 | 开关 + gap **12** + `icon_button`(More, 24)；卡右内距 16 |
| 目录卡 | 最小高 **54**、左右内距 16；文字 `font_size_sm` muted 左，「更新模型目录」outline small 右 |
| 空态 | 卡内竖列 gap 6、左右 18、上下 28；标题 `font_size_heading`、描述 `font_size_sm` muted，居中 |

服务卡整行可点进入编辑；开关、⋯ 各自独立命中（与原版一致）。

### 4.2 添加服务对话框

| 元素 | 规格 |
|---|---|
| 对话框宽 | 512（cpui 默认；两列，每列约 231） |
| 上楣 / 页脚 | 与编辑模型商同一套：自绘标题（左右 24）、内容区滚动（`max_h`）、取消固定在页脚；内容左右边距 24（`pl 4 / pr 20` + 面板 20） |\n| 内容 | 竖列 gap **10**：筛选输入框（fill）→ 分组标题 → 网格 |
| 分组标题 | 「用 API KEY 连接」，`font_size_sm` muted |
| 网格 | 每行 **2** 卡、行 gap **8**、列 gap **8**；不足 2 个补等宽空位（保持列宽一致） |
| 预设卡 | 最小高 **58**、左右 10、上下 8、圆角 10、1px 边框、底色 `background`，悬停 `muted` |
| 卡内行 | gap **10**、items_center；logo **22** |
| 卡内文字 | 竖列 gap **2**；名称 `font_size` medium；基址 `font_size_sm` muted（去掉 `https://`，空基址显示「自定义端点」）；两行 truncate |
| 选中 | 点击即进入编辑对话框（预设名/基址带入），不另设选中态 |
| 底部 | 右对齐 ghost「取消」 |

「自定义端点」没有 slug，走首字块（灰底「自」）。

### 4.3 编辑模型商对话框

| 元素 | 规格 |
|---|---|
| 对话框宽 | 512（cpui 默认；单栏上下，模型区不再左右分栏） |
| 内容 | 竖列 gap **12** |
| 标题行 | 横向 gap **10**、items_center；logo **32**（内部图 24.96）；右侧竖列 gap **1**：名称 `font_size_heading`、基址 `font_size_sm` muted，均 truncate |
| API key | 竖列 gap **4**：标签 `font_size_sm` muted + 一个容器框（fill，高 **32**、圆角 `theme.radius`、1px 边框、底色 `surface`；悬停 `border_strong`、内部聚焦 `accent`）内：输入框 `unframed` fill（内置遮蔽眼睛）+ 尾部测试连接 `Play` 图标按钮（24×24、ghost、tooltip「测试连接」）；眼睛与测试按钮都在框内右侧，框延伸到内容右缘 |
| 高级设置切换 | 与「该服务的模型」同款折叠头：`icon_button` chevron（24×24） + gap 4 + 标题 `font_size`；同行右侧余量放错误提示（`font_size_sm`，danger）；展开/收起走垂直折叠动效（`motion::fold_vertical`，≈0.2s，按上次测得的内容高度裁剪） |
| 高级字段行（展开） | 横向 items_start、gap **12**；标签列宽 **92**、上内距 8、`font_size`；控件列 fill、gap **4**（控件 + 说明 `font_size_sm` muted/danger） |
| 该服务的模型 | 可折叠，**默认折叠**（每次打开对话框重置，与高级设置同逻辑）：标题行（chevron 图标按钮切换 + 标题 + 右侧「拉取模型」small outline）→ 折叠内容（竖列 gap 8：搜索框 → 计数行（「已选 N / 共 M」`font_size_sm` + 右侧「全选 / 清空」文字按钮）→ 模型复选列表）；展开/收起走垂直折叠动效（≈0.2s） |
| 模型复选行 | 最小高 **36**、横向 gap 8、左右 4；名称 `font_size`、参数行 `font_size_sm` muted |
| 已添加模型 | 竖列 gap 8：标题行（标题 + 数量）→ 搜索框 → 已添加列表 → 手动输入行（自定义模型名手动项，与 API key 同款外框：`unframed` 输入框 fill + 框内尾部加号 `Plus` 图标按钮，tooltip「添加」，框延伸到内容右缘） |
| 已添加模型行 | 最小高 **42**、横向 gap 8、左右 8、圆角 8、底色 `muted.alpha(0.12)`（微弱浅灰）；名称 `font_size`、参数行 `font_size_sm` muted、右侧开关 + 「移除」；展开/收起参数面板同样走垂直折叠动效 |
| 模型参数面板（展开） | 与父行共用同一浅灰圆角块；竖列 gap 8、pl 40 / pr 8 / pt 4 / pb 8；每行两列：标签 `font_size_sm` muted 左对齐，值/控件（`ui.spacer()` 后）靠右对齐；上下文窗口 / 最大输出用 `number_input().steppers_around()`（减号 / 数值框 / 加号，数值框宽 110）；推理等级与支持附件为右对齐文本 |
| 页脚 | 固定在面板底部（不随内容滚动）：右对齐 gap 8，ghost「取消」+ primary「保存」 |

### 4.4 翻译页：免费源 / 模型商下拉

| 元素 | 规格 |
|---|---|
| 触发按钮 | 高 32、圆角 8、1px 边框、底色 `background`；内距 10；logo **16** + gap 6 + 名称 `font_size` + 右侧 `ChevronDown` 12 muted；宽度保持现状 200/220 |
| 下拉面板 | 宽 = 触发宽（200 / 220）、左缘与触发框左缘对齐（`DropdownMenu::width` + `Align::Start`）、圆角 8、1px 边框、内距 4、行高 **30** |
| 选项行 | 左右内距 **10**、logo **16** + gap 8 + 名称；当前项行尾 `Check` 12 且文字加深 |
| 免费源 logo | `FreeSource::Microsoft → microsoft`、`FreeSource::Google → google` |
| 测试连接（翻译页） | 免费源：发一句「Hello, world.」短翻译；大模型：给**当前模型商下选中的当前模型**发同一句短文本，走一次真实翻译请求（带 `disable_reasoning` 与代理），按模型回复判断连通；成功 toast「测试通过：{回复文本}」，失败「连接失败：{error}」。与模型配置页的 `GET /models` 探测不同 |

## 5. 对话框尺寸与滚动（2026-12-14 决策；2026-12-18 更正）

> **2026-12-18 更正**：“cpui 只能 512 宽”是当时只查了 `Ui::dialog` 得出的误判；cpui 0.4.0 另有可设尺寸的官方
> `Sheet` / `Drawer` / `FloatingPanel` / overlay 与自定义组件路径，Winc/plinth 的大面板设置也由应用自算宽度。
> 所有者已裁决：模型配置/添加模型商面板**已精修，暂不重构替换**；大面板方案（`Sheet` 960 等）仅作为备选设计留档
> [Q-161 方案](../plans/q-161-cpui-official-alignment.md) §3 与 [research/22](../research/22-cpui-official-alignment.md)，
> 后期需要时再单独立项；下方 512 单栏内容保留为历史实现记录。

cpui 的 `Dialog` 宽度固定 512（`popup.rs` 的 `DIALOG_WIDTH`；结构体只有 `ui / id / title`，
公开方法只有 `title()` / `children()`，没有宽度入口）。所有者拍板：**先用官方 512 尺寸
实现，保持横竖对齐，之后再精细调整一轮**；本轮不动 cpui，也不自绘模态。

- 添加服务：512 宽、2 列网格（每列约 231）。
- 编辑模型商：512 宽、单栏上下：标题 logo → API key → 高级设置 → 该服务的模型 →
  已添加模型 → 页脚。
- 滚动：**不套小容器滚动**（列表不 scroll）。编辑框内容超出时只让内容区滚动，
  **标题（上楣）与取消/保存（页脚）固定**；内容区最高 = 窗口高 − 220
  （面板边距 / 标题 / 页脚 / 内边距），最小 240。
- 左右留白：只给滚动容器上下限位（`max_h`）；内容列 `pl 4 / pr 20`（含面板 20 内边距后视觉各 **24**），标题与页脚同边距；滚动条右缘距面板边框 **6**，内容与条之间 13（悬停加宽后 8）。滚动条 overlay 在容器右缘，默认不占内容宽；内容与条之间 8（悬停加宽后 4），极限值 = 条最宽 10 + inset 2 + 安全 4 = 16。
- 控件同行一致：API key 的「测试连接」收进输入框外框内（与遮蔽眼睛同排靠右），外框占满整行到内容右缘；
  同一行不出现不等高、不等宽的控件。
- 编辑框内两条发丝分隔线（高级设置之后、模型区之后）与内容等宽，不缩进。
- 面板外点击 / Esc：编辑模型商与添加服务都随 cpui scrim 关闭并丢弃草稿；
  `dialog_dismissed` 必须在 `ui.dialog(..)` 声明之后的同一帧查询（声明前查恒为 false，P-012）。
- 探测反馈（拉取模型 / 测试连接）：**不在行内加提示行**（出现/消失会撑高面板闪动）。
  进行中只体现在按钮上（「拉取模型」文字不变、前置图标换 spinner 旋转并禁用；测试连接按钮
  保留占位、忽略点击）；
  结果（成功/失败/空结果）统一进底部 toast 气泡。
- 已知缺口（下一轮）：512 宽下无法还原原版的两栏模型区；模型参数的 chips 与展开行
  交互留到交互轮。

### 5.1 滚动条与内容边距

全局标准见 [layout-standards](layout-standards.md)：当前滚动条距面板边 6、条最宽 10，
内容边距最小 18、推荐 22–24；本对话框取 **24**（安全 8），标题 / 内容 / 页脚统一。

## 6. 与现状的差异清单

1. 模型页：一张大卡 + `row_divider` → 每服务一卡（另加空态卡与目录卡的间距 8）。
2. 服务图标：`IconName::Server` → 彩色 logo（24）。
3. 添加服务：2 列无图 → 3 列带图，卡尺寸 58/10/8/圆角 10。
4. 编辑模型商：无标题 logo、窄对话框、标签列 96 → logo 32、960 宽、标签列 92、两栏中缝竖线。
5. 翻译页：原生 `select` → 自绘带 logo 下拉（免费源与模型商）。
6. 新增 `settings/provider_logo.rs`、`assets/provider-logos/`。

## 7. 实施顺序与自验

每步独立提交，门禁全绿（fmt / clippy / test / check-size / check-secrets）。

1. **资产 + 组件**：复制 SVG/生成 PNG + `provider_logo`（slug 表、首字、缓存）+ 单测。
2. **也是**：cpui `Dialog::w`（独立提交）。
3. **模型页服务卡**：每卡布局 + logo；布局测试锁卡高、logo 24、卡间距 8。
4. **添加服务对话框**：760 宽、3 列、卡 58 高、logo 22；测试锁三列等宽与卡高。
5. **编辑模型商**：960 宽、logo 32、两栏与 92 标签列；测试锁标题 logo 与两栏分界。
6. **翻译页下拉**：自绘触发与选项带 logo；测试锁触发高 32 与选项 logo 16。

自验方式：`cargo run -p aimio-app --example shot -- --page settings/model …` 出图与
`briefs/444` 同尺寸（1400×900）对照；关键对齐写成布局测试（`tests/layout.rs`），
不靠截图目测；UI 类交付按 [standards/10](../standards/10-ui-delivery.md) 过所有者目测。

## 8. 风险与未决

- **暗色主题**：白底圆角块沿用原版固定白；若暗色下刺眼，改为 `theme.surface` 需实测后定。
- **PNG 缩放**：128 源图缩到 22/24/32/16 均为缩小，无模糊；不要再用 40 以上尺寸。
- **首字为中文**：原版 `is_alphanumeric` 取中文字符时显示单字（数值上可行），字号 0.5×
  可能偏大，实机看「智」「硅」两例再定。
- **cpui 改动**：本机 cpui 工作树（路径见 `local/paths.md`）是共享工作树，本次新增 API 后要核对其它项目
  是否仍能构建；P-011 的升级核对流程照走。
- 原项目 `provider_logo` 的白底 α0.94、圆角 5、图 0.78 均按实物；若所有者实机觉得
  白底在暗色下太重，单独一轮调整。
