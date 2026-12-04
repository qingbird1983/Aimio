# P-006-真实-provider-验证与-DeepSeek-接口事实

- 日期：2026-12-04（Q-007 真实接口验证轮）
- 环境：`loommd-translate::OpenAiCompatible` / DeepSeek `deepseek-flash` / Windows / release 真机

## 坑 1：DeepSeek 的 base_url 不带 `/v1`

- 官方文档（api-docs.deepseek.com，2026-12-04 核对）：OpenAI 格式 `base_url` = `https://api.deepseek.com`，
  Anthropic 格式 = `https://api.deepseek.com/anthropic`。
- 手写 `/v1` 会打到不存在的地址返回 404（网上大量旧示例仍带 `/v1`，属过时信息）。
- 本项目 `endpoint()` 拼 `{base_url}/chat/completions`，与官方 curl 一致；base_url 末尾斜杠会被 trim。

## 坑 2：模型名已换代

- `deepseek-chat` / `deepseek-reasoner` 是旧名（官方更新日志写原定 2026-07-24 停用）；
  现为 `deepseek-flash`（DeepSeek-V4.1-Flash-1017）与 `deepseek-v4-pro`。
- 旧名 `deepseek-v4-flash` 仍被接受但模型已退役，请求由 Flash 承接并按 Flash 计费。
- 预防：模型名一律来自配置，不写死在代码里；接入文档要标注核对日期。

## 坑 3：思考模式默认开启，翻译要显式关掉

- `deepseek-flash` 等模型**默认开启思考**：思考内容在 `reasoning_content`（流式是 `delta.reasoning_content`），
  最终回答在 `content` / `delta.content`——两个字段分离。
- 关闭方式：请求体加 `"thinking": {"type": "disabled"}`。
- 本项目只解析 `delta.content`，所以思考内容会被忽略（不会串进译文），但开着思考会白烧 token 和时间。
- **不能无条件发这个参数**：其他 OpenAI 兼容服务（OpenAI / 通义 / Kimi）不认识 `thinking`，会 400。
  所以做成配置项 `provider.disable_reasoning`，缺省不发（见 roadmap §4 决策日志）。

## 坑 4：真实网络比 mock 快得多，中断测试窗口要重新估

- mock provider 每段有 120ms 人为延迟；真实 `deepseek-flash` 每段约 0.2~0.5 秒。
- sample.md 的缺失段（4 段）在 4 秒内跑完，自动化点击落下去时翻译已结束——与 P-004 坑 4 同类。
- 长文档（290 段）才有充裕窗口：实测 5 秒到 18/290，中断后「保留已译 49 段」与缓存 49 条一致，
  续译进度显示 `12/241`（只补未译段）。

## 坑 5：HTTP 错误串是英文技术信息（已修，2026-12-04）

- 无效 key 时 ureq 给出 `http status: 401`，直接显示在状态栏——行为本身正确（失败段保留原文、
  其余译文仍在、不整体失败），但非技术读者看不懂。
- 修法：`ureq::Error::StatusCode(code)` 单独映射为 `ProviderError::Status { code }`，
  其余（连接失败 / 超时 / DNS）才落 `ProviderError::Http` 保留底层描述；`message(locale)` 按状态码
  取 i18n 文案（401 / 402 / 403 / 404 / 429 / 5xx / 其他）。
- **坑中坑**：ureq 3.5 的 `Error::StatusCode(u16)` 只在 4xx / 5xx 时出现，其他错误是 `Io` /
  `Timeout` / `HostNotFound` 等变体——不要把所有错误都塞进 `to_string()`，否则状态码丢失。
- 实测：无效 key → 状态栏「16 段失败：API key 无效或已过期（HTTP 401）」。

## 坑 6：提示词让模型对"含代码的句子"过度保守（已修，2026-12-04）

- 现象：`with \`inline code\` and **bold**.` 整句未译；`The quick brown fox jumps over the lazy dog`
  这类示例句也原样保留。
- 结构侧没问题：标题层级、粗体 / 斜体 / 行内代码 / 链接 / 删除线、任务列表、表格管道与对齐行、
  代码围栏、引用、脚注、图片 data URL **全部保留**（导出文件逐项核对）。
- 根因：`SYSTEM_PROMPT` 强调"代码、行内代码、URL、标识符一律不翻译"，模型把整句自然语言也一并保留。
- 修法：提示词改成正反两面——① 翻译所有自然语言，句子里出现代码或标记时只保留它们本身；
  ② 明确列出"不翻译的只有这些"（标记语法符号、代码块 / 行内代码内容、URL、路径、命令、标识符）；
  ③ 带一个含行内代码的输入 / 输出示例。
- 实测回归：整句英文（`The quick brown fox …`）已译、`**bold**` 里的词也译了；
  Markdown 结构仍全部保留。

## 坑 7：提示词再放宽也清不掉零散单词（残留，已记 backlog）

- 修完坑 6 后仍有单词级残留：`with`（介词）、表格里的 `virtualization`、表头 `English`。
- 原因：这是模型对"术语 vs 自然语言"的判断边界，单靠提示词穷不尽；反复调提示词是 yak shaving。
- 处置：记 backlog「零散英文单词未译」，触发条件是所有者觉得漏译影响阅读。
- 教训：提示词修复要按"验收点"界定范围——整句漏译是缺陷，单个术语保留是合理取舍。
