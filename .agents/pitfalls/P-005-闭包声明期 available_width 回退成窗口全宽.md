# P-005 · scroll 声明期 available_width 回退成窗口全宽,把网格挤出主区

- 发现:2026-12-13(Q-085,窄窗 900 宫格截图卡片 268px 溢出主区)
- 环境:cpui `Ui::available_width` + `ui.scroll().children_with_response`

## 坑

在 `ui.scroll()` 的 children **声明闭包里**调 `ui.available_width()`,它返回的是**窗口全宽**
而不是滚动视口宽——cpui 的实现是 `widths.get(父容器 id).map_or(window)`,声明期父容器
还没被测量,回退成窗口宽。用这个宽算网格列数,卡片总宽 > 主区宽,整行横向溢出。
旧实现(W6)同样调用了它,只是窗口大 + 「留 6px 余量」把问题盖住了(P-001 同款「能跑就交」)。

## 修法与口径

网格体宽的可靠来源 = **`ui.window_size()` − 侧栏宽**(顶栏面包屑 breadcrumb 已用同一
口径)。凡是要在 scroll/list 声明闭包里按容器宽布局的,都用这个口径;
`available_width` 只在**已被测量的兄弟层**用(或干脆不用)。

## 锁

tests/layout.rs `gallery_cards_keep_ratio_columns_and_gap` 锁定各断点列宽/gap/底对齐;
窄窗溢出由该测试的「最后一列在窗口内」断言覆盖(1440 之外,900 宽由转场测试间接覆盖)。
