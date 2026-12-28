# aimio-config

配置与状态文件：配置目录定位、JSON 读写。Q-008 交付。

## 用途

- **配置目录**（`config_dir` / `default_path`）：Windows 为 `%APPDATA%\Aimio\config.json`，
  其余平台为 `$XDG_CONFIG_HOME/aimio/config.json` 或 `~/.config/aimio/config.json`。
  密钥存这里，**不入库**（`scripts/check-secrets` 收尾必跑）。
- **配置内容**（`Config`）：`theme`（`system` / `light` / `dark`）、
  `language`（`auto` / `zh-CN` / `en-US`，默认 `auto` 跟随系统）、
  `provider`（`base_url` / `model` / `api_key` / `disable_reasoning`）。字段全部带默认值，
  配置文件缺字段按默认值补齐。
- **读写**（`Config::load` / `Config::load_read_only` / `save`）：文件不存在视为默认配置（首次运行）；读到其他格式版本即拒绝；
  `save` 会创建缺失的父目录，并始终写出当前格式版本。`load` 读到旧版本会迁移并落盘；
  `load_read_only` 走同一迁移/归一规则但绝不写回原文件（`aimio-core settings` 只读校验用）。
- **显示格式**（`display` 模块；Q-156 / Phase-28）：`ContentFormat::{Md, Txt, Code, Image}`
  （配置值 `md` / `txt` / `code` / `image`）、设置弹窗分组 `FormatCategory::{Document, Code, Image}`；
  `AVAILABLE = [Md, Txt, Code, Image]`，`DEFAULT_DISPLAY = [Md]`（全新配置与旧配置缺省都只显示 `.md`，
  缺字段按默认补齐）；扩展名表、`category()`、`extensions()`、`ContentFormat::of_path` 是格式单一真源，
  未开放格式（bmp/ico/avif/tiff/heic、mdx、音视频、压缩包等）不在表内、不显示。
- **最近历史**（Phase-17）：`recent` 存最近打开的文档（上限 50）、`recent_workspaces` 存最近使用的
  工作区（上限 20）；`remember_document` / `remember_workspace` 按同一路径归一规则去重置顶，
  `clear_recent` 同时清空两类（缺字段的旧配置按空列表补齐，不升格式版本）。

```json
{
  "version": 1,
  "theme": "light",
  "language": "auto",
  "provider": {
    "base_url": "https://api.deepseek.com",
    "model": "deepseek-flash",
    "api_key": "…",
    "disable_reasoning": true
  }
}
```

`disable_reasoning`：DeepSeek 等模型**默认开启思考**（内容走 `reasoning_content`），翻译不需要推理，
设 `true` 会在请求里发 `thinking: {"type": "disabled"}`。其他 OpenAI 兼容服务不认识该参数，
所以缺省不发送——只在明确需要时设 `true`。

**DeepSeek 接入要点**（2026-12-04 核对官方文档）：`base_url` 用 `https://api.deepseek.com`
（**不要加 `/v1`**，会 404）；模型名用 `deepseek-flash` / `deepseek-v4-pro`
（`deepseek-chat` / `deepseek-reasoner` 旧名已退役）。

## 安装 / 用法

workspace 内依赖：`aimio-config = { workspace = true }`；单独构建 `cargo build -p aimio-config`。

```rust
use aimio_config::{Config, default_path};

let path = default_path().expect("配置目录可用");
let config = Config::load(&path).unwrap_or_default();
println!("主题 {:?}，语言 {:?}", config.theme, config.language);
```

环境变量 `AIMIO_API_KEY` / `AIMIO_BASE_URL` / `AIMIO_MODEL` 优先级高于配置文件
（合并逻辑在 `aimio-translate::OpenAiCompatible::from_sources`）。

## 测试

```bash
cargo test -p aimio-config
```

## 依赖边界

零 UI、零网络；只依赖 serde / serde_json。gpui-kit 接触面不进入本 crate（standards/01 §2）。
