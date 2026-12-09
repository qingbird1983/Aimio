# P-028 gpui 高阶闭包：`Fn not general enough`——内联到 builder 调用处且不注解参数类型

> 模板文件：复制本文件为 `P-NNN-短slug.md`（NNN 三位递增编号）后删除本行；单篇 ≤ 80 行。
> 新增前先检索既有条目去重——同类坑更新原文件，禁止平行开新文件。

## 现象

（2026-12-09，Windows，Q-070）给 `Editor::context_menu(f)`（gpui-component 0.12，签名
`impl Fn(NativeMenu, &mut Window, &mut App) -> NativeMenu + 'static`）传闭包，两种写法都编译失败：

- 闭包**分离定义**（`let f = move |menu, _w, _cx| {...}` 再传给 builder）→
  `type annotations needed`（闭包在定义点推断不出参数类型）；
- 参数**手写类型注解**（`|menu: NativeMenu, _window: &mut Window, _cx: &mut App|`）→
  `implementation of Fn is not general enough`：`fn(NativeMenu, &'2 mut Window, &mut App)`
  必须对**任意生命周期** `'1` 实现——手写注解把 `&mut Window` 钉在具体生命周期上，
  高阶 trait bound（HRTB）不成立。

## 根因

这类 builder 接口要求 `for<'a> Fn(&'a mut Window, ...)`。Rust 闭包只有**不写参数类型注解**
时才由编译器按期望 bound 推出高阶签名；一旦手写注解就退化成单一生命周期的 FnOnce/Fn。
分离定义时闭包与使用点解耦，推断上下文丢失，两头不讨好。

## 修复

**闭包内联在 builder 调用处，参数不写类型注解**，让推断点落在 bound 上：

```rust
Editor::new(&self.editor_state)
    .context_menu(move |menu, _window, _cx| { menu.menu(label, action).separator()... })
```

（`menu` 的方法链只调 `NativeMenu` 自身方法，推断自然收敛。）需要捕获的状态（如 `locale`）
在闭包外取值后 `move` 进去——闭包签名里拿到的 `App` 是 gpui 的全局 App，**不是**应用实体，
取不到本项目状态。

适用于所有 gpui / gpui-kit 的高阶回调：`on_action`、`on_drag_move`、`deferred` 内的
`render` 闭包同理——先试「内联 + 无注解」，不行再 `cx.listener`。
