# 品牌图标（brand）

Aimio 的项目图标，**原创几何图形**（非第三方素材），许可随仓库 [LICENSE](../../../../LICENSE)。

## 图形口径

- 1024×1024 画布，深墨蓝圆角底板 `#101C33`（圆角 196）。
- **外缘高光**：内侧一圈模糊柔光 + 细亮线 + 内高光 + 外暗线，四层叠出玻璃质感的边。
- **AM 连字**：A（白 `#FFFFFF`）与 M（蓝 `#4C9BFF`）共用一个谷底；A 在前层，M 在后层向右下错开 16 / 4。
- **A 的横杠**：右端与右腿完全断开，留约 20 的净空，横杠只与左腿相连。
- 小尺寸（16 / 24 / 32px）用 `aimio-icon-small.svg`：笔画 92 → 124，高光环加粗，保证小尺寸还认得出。

## 文件

| 文件 | 用途 |
|---|---|
| `aimio-icon.svg` | **主图标**（带底板），SVG 源，改设计只改它 |
| `aimio-icon-small.svg` | 小尺寸版（16 / 24 / 32px），笔画加粗 |
| `aimio-mark.svg` | 透明底版（浅色背景用），A 深墨、M 蓝 |
| `png/aimio-icon-{16,24,32,48,64,128,256,512}.png` | 各尺寸位图（16–32 来自 small 版） |
| `aimio.ico` | Windows 图标，内嵌 16 / 24 / 32 / 48 / 64 / 128 / 256 七帧 |
| `alternate/paper/` | **备选方案**（纸页 + 手写 + 羽毛），未采用，保留供参考 |

## 重新导出

PNG 与 ICO 是 SVG 的派生产物，改完 SVG 跑：

```bash
npm i --no-save sharp          # 临时依赖，node_modules/ 不入库
node scripts/export-icons.mjs  # 加 --preview 额外生成 tmp/icon-preview.png 目测图
```

> 主图标的连字与高光都是纯矢量，不依赖系统字体，任何平台渲染一致。

## 尚未接线

窗口图标、打包资源与 README 引用都还没接（backlog）——目前只有资产。
