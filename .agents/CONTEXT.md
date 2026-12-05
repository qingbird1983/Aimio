# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-06（会话主题：**Q-035 内置模型商 + 拉取模型 + 测试连接**；Q-037 待做）

## 当前状态（对照 roadmap 看板）

- **Q-035 ✅ 真机验证通过**：DeepSeek / OpenCode Go / 智谱 GLM 三家预设；拉取模型列出可选，
  测试连接显示模型数与延迟；关闭思考模式沿用 `thinking.type = disabled`。
- **Q-036 ✅**：窗口化翻译（首屏 8 段、滚到哪译到哪）。
- **Q-034 ✅**：缓存迁到 `%APPDATA%\LoomMD\cache\<hash>.json`，设置页可清除。
- **Q-033 / Q-032 / Q-030 ✅**；**Q-031 代码收口，另存为 / 导出到待手验**；**Q-027 待目测**。
- **Q-037 未开始**：流式回填，所有者已选**原地逐块回填**（方案 B，架构级）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-035）

- **预设**：`loommd-config` 新增 `ProviderKind { DeepSeek, OpenCodeGo, ZhipuGlm, Custom }`
  与 `preset()`；配置里 `provider.kind` 落盘。默认模型依据官方文档：
  DeepSeek `deepseek-flash`（`/models` 实测存在）、OpenCode Go `deepseek-v4-pro`
  （`https://opencode.ai/zen/go/v1`）、智谱 `glm-5.2`（GLM-5.3 起 `thinking.type=disabled` 会报错）。
- **接口**：`TranslationProvider::list_models()` 默认返回 `ProviderError::Unsupported`；
  `OpenAiCompatible` 请求 `GET {base_url}/models` 解析 `data[].id`。
- **设置页**：模型商下拉（`ChoiceKey::Provider`）→ 写入 base_url / 模型并同步输入框；
  「拉取模型」成功后填第一个模型 + 显示「可用模型」下拉（`ChoiceKey::FetchedModel`）；
  「测试连接」显示 `{count} 个模型，{ms} ms` 或失败原因；顶部一行显示结果消息。
- **状态**：`App.fetched_models` 仅在本次会话有效；换模型商清空。
- **拆分**：`settings_view.rs` 超过 600 行，provider 写回/拉取/测试处理移到
  `settings_provider.rs`（check-size 恢复通过）。
- **i18n**：新增 15 条中英文案；品牌名（DeepSeek / OpenCode Go）列入允许同文清单。

## 验收证据（分级，不混用）

- **passed（真机，2026-12-06，真实 DeepSeek）**：切到 DeepSeek 后 base_url 自动填
  `https://api.deepseek.com`、模型 `deepseek-flash`；「拉取模型」返回 2 个
  （`deepseek-flash` / `deepseek-v4-pro`），消息「已获取 2 个模型，已填入 deepseek-flash」，
  出现「可用模型」下拉；选 `deepseek-v4-pro` 后模型框与下拉同步更新；
  「测试连接」显示「连接正常：2 个模型，106 ms」。
- **passed（单测）**：`builtin_provider_presets_fill_endpoint_and_model`（三家非空、自定义空）。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`、
  check-size、check-secrets。
- **not run**：OpenCode Go / 智谱 GLM 的真实请求（无对应 key）；关闭思考模式未在真实翻译中
  观察 token/时延变化（仅确认请求体会带 `thinking`）。
- **not run（UI）**：设置页「消息行」出现/消失会让下方卡片整体上下跳动约 25px（测试点击坐标
  因此漂移）；功能不受影响，未改布局。

## 上一轮（Q-036）

- 窗口化翻译：`visible_source_blocks` 纯函数 + 400ms 轮询 `ListState::logical_scroll_top()`；
  原文视图 1:1，译文视图按渲染块比例 + 前后各一块；失败段不自动重试。

## 下一步（按优先级，注明阻塞项）

1. **Q-037 流式回填（原地逐块）**：所有者已选方案 B。右栏从「整篇一个 TextView」改为
   块级渲染（每块独立实体），流式只更新当前块；滚动、选择、宽度变化、缓存复用都要重建。
   建议先做探针：单块 TextView 的创建/更新成本、块列表滚动同步。
2. **所有者手验**：Q-031 另存为 / 导出到；Q-027 品牌图标目测。
3. 模型商清单后续可再补；当前三家已按所有者指定实现。

## 坑与注意

- **Popover 在卡片底部会被窗口边缘夹住**：设置页最下方那行下拉打开后，菜单看得见但点击
  落在内容区会被当作「点外部」直接关掉；把「可用模型」行上移到「模型」行下方后正常。
  新增靠近底部的下拉时，优先放在卡片上半部，或复测点击。
- **设置页顶部消息行使布局跳动**：出现/消失约 25px；自动化点击前先截图确认坐标。
- **`thinking.type = disabled` 不是所有模型都收**：智谱 GLM-5.3 及以上会报错，预设因此用
  `glm-5.2`；DeepSeek `deepseek-flash` 官方支持。
- **`/models` 失败不阻断手填**：部分兼容服务没有该接口，返回 `Unsupported`。
- **拉取结果只在会话内**：不写配置；重启后需重新拉取（模型名本身已落盘）。
- **环境变量覆盖仍优先**：`OPENAI_*` 等覆盖项存在时，设置页会提示，和配置文件不一致属预期。
- **Q-036 窗口映射**：TextView 块数 == Markdown 顶层块数；不要按翻译单元索引映射。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`。
- **临时真机探针**：`--mock-translator` 不花 token；截图 `CopyFromScreen`；用完删 `tmp/q0*`。
