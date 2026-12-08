# ADR-0006：用户目录 JSON 配置与模型基座/功能配置分离

- 状态：生效
- 日期：2026-12-04（2026-12-06 演进至 config v6）
- 关联：[ADR-0004](ADR-0004-translation-unit-and-cache-format.md) · [phase-5-model-providers.md](../plans/phase-5-model-providers.md) · [phase-6-free-translation.md](../plans/phase-6-free-translation.md)
- 取代：早期单 provider 扁平配置结构（v1/v2）
- 何时读：修改 `aimio-config` 数据结构、新增功能配置或接入新模型服务商前

## 背景

应用需要安全存储 API key、多工作区路径、界面偏好与多账号模型配置；初期扁平 `provider` 字段在扩展多商多模型与免费翻译源时导致返工，且不同功能（翻译/未来润色）对同一模型的调用参数（如是否关闭思考）不应互相覆盖。

## 决策

1. **配置目录与格式**：Windows 存 `%APPDATA%\Aimio\config.json`（其他平台走 `$XDG_CONFIG_HOME/aimio/` 或 `~/.config/aimio/`），使用 JSON（复用 `serde_json`）；环境变量 `AIMIO_BASE_URL` / `AIMIO_MODEL` / `AIMIO_API_KEY` 保留覆盖能力；损坏配置先改名 `.json.bad` 保留现场。
2. **两层模型实体**：模型商采用 `ProviderProfile` / `ModelProfile` 两层实体，同一内置预设允许创建多个实例（不同账号/key，内部 ID 自动后缀、名称唯一）；工作区路径统一绝对化并规范去重。
3. **模型基座与功能配置分离（config v6）**：`providers` 只描述“有哪些可用模型与凭据”；`features.translation` 独立保存翻译引擎分段（免费源 / 大模型）、免费源选择、模型引用与翻译专用参数（如 `disable_reasoning`）。
4. **思考参数按需发送**：`disable_reasoning` 仅在开启时发送 `thinking: {"type": "disabled"}`（如 DeepSeek 根域名 `https://api.deepseek.com` 不加 `/v1`），默认不发以防其他兼容接口报 400。

## 理由

- 复用 JSON 避免新增 TOML 依赖；基座与功能分离让模型页不再承担业务参数，避免不同功能互相污染。

## 后果

- 积极：支持多账号、免费源开箱即用与平滑迁移（v1/v2 → v6 且 `#[serde(default)]` 兜底）。
- 代价：新增配置字段必须同步考虑旧版本迁移（`LegacyConfig` / `from_v1`）。
