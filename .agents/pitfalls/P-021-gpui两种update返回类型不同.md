# P-021：`Entity::update` 返回 `T`，`WeakEntity::update` 才返回 `Result`

**日期**：2026-12-05（Q-023 关窗 flush）

## 现象

在 `on_window_should_close` 里照抄 `save.rs` 的既有写法：

```rust
let app = weak.upgrade();                       // → Entity<App>（强引用）
app.update(cx, |this, cx| this.flush_before_close(cx)).ok();
```

编译报 `E0599: no method named 'ok' found for unit type '()'`。

## 根因

gpui 两种 `update` 的返回类型**不同**：

- `Entity<T>::update(cx, f)` —— 强引用，租借失败直接 panic，返回闭包的返回值 `T` 本身；
- `WeakEntity<T>::update(cx, f)` —— 弱引用，实体可能已释放，返回 `Result<T, …>`。

`save.rs` 里那些 `.ok()` / `.unwrap_or(false)` 全都出现在 `confirm_unsaved` 的按钮回调里，
那里拿的是 `WeakEntity`，所以返回 Result；`should_close` 拦截里 `weak.upgrade()` 之后已是强引用。
照抄形态不看接收者类型就会撞上。

## 修复 / 辨别

```rust
// 强引用（Entity）：直接调，失败即 panic —— 与「实体必然活着」的前提一致
app.update(cx, |this, cx| this.flush_before_close(cx));

// 弱引用（WeakEntity）：才需要 .ok() 丢弃「实体已没了」的分支
weak.update(cx, |this, cx| …).ok();
```

判别口诀：**升级过再 update 的不用 `.ok()`；没升级的直接 update 才要**。
写之前先看变量是 `Entity` 还是 `WeakEntity`，不要从邻近代码「长得很像」就照抄。
