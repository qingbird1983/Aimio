# Q-053 全局快捷键：动作表、默认键位与界面展示

- **何时读**：加快 / 改快捷键、调整菜单与气泡里的键帽、或改 `shortcuts.rs` 的动作表。
- **一句话**：一张表定义「动作 id / 文案 / 默认键 / 动作构造」，启动时生成 `KeyBinding`，
  菜单行尾、气泡、设置页显示同一份当前键位；`config.shortcuts` 可覆盖默认键。

## 1. 目标

1. 主要功能都能用键盘完成：布局三档、翻译、译文 / 对照、新建文档，加上原有的保存 / 另存为 /
   打开文件 / 添加文件夹 / 侧栏开关 / 设置。
2. 菜单里带快捷键的条目、带快捷键的按钮气泡，都把当前键位显示出来（键帽样式与设置页一致）。
3. 键位可配置（`config.shortcuts`：动作 id → keystroke），显示与注册都从同一份配置读。

## 2. 非目标（本轮不做）

- 跨平台修饰键改写（macOS 的 ⌘）。表里统一 `ctrl-`，`secondary-` 由 gpui 按平台解析。
- 同键位冲突时自动迁移另一个动作：只提示「某某已经用了这个组合」，由用户改回。

## 2.1 录制与恢复默认（设置页）

页面按「应用与窗口 / 文档 / 视图 / 翻译」分组（`Def.group`），页头是「快捷键」+ 右上角搜索框；
卡片内所有横发丝线左右缩 18（两头不到边），与设置页其它分区统一。

- 搜索框过滤动作名（当前语言文案，大小写不敏感），无结果显示空态。

- 点键位按钮进入录制：按钮显示「按下新的快捷键…」、边框加深；再按组合即保存。
- **必须带 Ctrl / Alt / Cmd**，否则提示「请带上 Ctrl、Alt 或 Cmd」。
- `Esc` 取消；`Backspace` / `Delete` 恢复默认。
- 与其它动作重复时提示「「某某」已经用了这个组合」，不改配置、留在录制态。
- 自定义过的行动作名右侧出现垃圾桶（气泡「恢复默认」），点它删掉覆盖并重绑。
- 录制态的动作 handler 全部空转（`shortcuts::guarded`），所以按 Ctrl+S 不会先保存。
- 保存后 `rebind`：取出现有绑定、过滤掉本表动作、整体写回，再按新配置生成——旧键立即失效。

## 3. 动作与默认键

| id | 文案 | 默认键 |
|---|---|---|
| `save` | 保存 | Ctrl+S |
| `save_as` | 另存为… | Ctrl+Shift+S |
| `open_file` | 打开文件… | Ctrl+O |
| `new_document` | 新建文档 | Ctrl+Shift+N |
| `add_folder` | 添加文件夹 | Ctrl+Shift+O |
| `toggle_sidebar` | 收起 / 展开侧栏 | Ctrl+] |
| `settings` | 设置 | Ctrl+, |
| `layout_source` | 源码 | Ctrl+1 |
| `layout_split` | 分栏 | Ctrl+2 |
| `layout_preview` | 预览 | Ctrl+3 |
| `translate` | 翻译 | Ctrl+T |
| `translation_replace` | 译文 | Ctrl+Shift+1 |
| `translation_side_by_side` | 对照 | Ctrl+Shift+2 |

**为什么不给「新建文档」用 Ctrl+N**：编辑器（gpui-component 的 `EditorState`）占用了 Ctrl+N，
键盘事件先被更深的上下文吃掉，应用级绑定收不到。真机实测确认后改为 Ctrl+Shift+N。

## 4. 架构

```
config.shortcuts: BTreeMap<String, String>   // 动作 id → "ctrl-shift-s"
        │
        ▼
shortcuts::DEFS ── stroke() ── keystroke() ──┬─ boot: KeyBinding::load → cx.bind_keys
   (id/文案/默认键/构造)                      ├─ 菜单行尾: cap() → Kbd
                                             ├─ 气泡: Hint::keys(Keystroke) → Kbd
                                             └─ 设置页: 列表 + Kbd
```

- **注册**：`boot.rs` 调 `shortcuts::bindings(&config, cx)`；`Esc`（关菜单）仍是 context 限定绑定。
- **动作**：新增七个 `actions!` 在 `shortcuts.rs`；全部 `.on_action` 注册集中在
  `shortcuts::attach_actions`（`app.rs` 有 600 行上限）。
- **显示**：`App::shortcut(id)` / `shortcut_cap(id)` 从配置取当前键；`shortcuts::label()`
  输出 `Ctrl+Shift+S` 形式的纯文本（分段控件气泡用）。
- **拆分**：图标按钮与 `Hint` 从 `title_bar.rs` 挪到 `toolbar_button.rs`（守住 600 行）。

## 5. 验收

- 真机：Ctrl+2 切分栏、Ctrl+T 打开译文、Ctrl+Shift+N 在文档目录新建并打开空白文档、
  Ctrl+Shift+2 进对照；布局分组气泡显示「源码  Ctrl+1」。
- 菜单：更多面板「译文 / 对照 / 打开文件 / 保存 / 另存为」行尾键帽；右键菜单「另存为」「翻译这篇」。
- 气泡：侧栏收起按钮「收起 / 展开侧栏  Ctrl+]」。
- 设置页快捷键列表 13 项。
- 录制（真机）：点「分栏」键位 → 按钮显示「按下新的快捷键…」→ 按 Ctrl+Shift+K →
  按钮变 Ctrl+Shift+K、出现垃圾桶、`config.json` 写入 `ctrl-shift-k`；返回文档后
  Ctrl+Shift+K 切分栏、Ctrl+2 不再切；点垃圾桶恢复 Ctrl+2 并清空配置。
- 单测：默认键全部可解析、动作 id 唯一、配置覆盖优先、Shift 上档字符还原。

## 6. 坑

- `Keystroke::parse` 只收 `&'static str`，动态配置值要用 `parse_with_os`。
- `KeyBinding::new` 同样只收 `&'static str`；配置驱动的绑定用 `KeyBinding::load`。
- 编辑器上下文会吞掉 Ctrl+N 一类「看起来全局」的键；新键位要真机在编辑器里试。
- Shift+数字在 `KeyDownEvent` 里是上档字符（`9` → `(`），保存前用 `base_key` 还原并补 Shift，
  否则配置里会出现 `ctrl-(`。
- gpui 的 keymap 没有按 action 删除的接口，`clear()` 会连组件库的输入框绑定一起清掉；
  重绑必须先克隆现有绑定、过滤、再整体写回。
- 点击 div 不会给键盘焦点；录制前要 `window.focus(&shortcut_focus)`，按键才冒泡到根节点。
