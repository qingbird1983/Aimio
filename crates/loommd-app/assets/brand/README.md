# 品牌图标（brand）

LoomMD 的项目图标，**原创几何图形**（非第三方素材），许可随仓库 [LICENSE](../../../../LICENSE)。

## 图形口径

- 512×512 画布，深墨圆角底板 `#12151B`（圆角 96），1px 极淡内描边（白 10% 不透明度）保住深色环境下的轮廓。
- **L**（强调色 `#42A5F5`，与侧栏 `.md` 文件图标同蓝）：左竖 + 一条贯穿到底的横。
- **M**（白 `#FFFFFF`）：两竖 + V，立在 L 的横上——L 托住 M，读作「LM」连字。
- 等粗描边 48、圆头圆角；几何全部落在整数坐标上，改设计只动这四个数：竖 x = 120 / 228 / 392，竖 y = 124 → 388，V 顶点 (310, 244)。

## 文件

| 文件 | 用途 |
|---|---|
| `loommd-icon.svg` | **主图标**（带底板），SVG 源，改设计只改它 |
| `loommd-mark.svg` | 透明底双色版（M 改深墨），浅色背景上用 |
| `png/loommd-icon-{16,24,32,48,64,128,256,512}.png` | 各尺寸位图 |
| `loommd.ico` | Windows 图标，内嵌 16 / 24 / 32 / 48 / 64 / 128 / 256 七帧 |

## 重新导出

PNG 与 ICO 是 `loommd-icon.svg` 的派生产物，改完 SVG 跑：

```bash
npm i --no-save sharp          # 临时依赖，node_modules/ 不入库
node scripts/export-icons.mjs  # 加 --preview 额外生成 tmp/icon-preview.png 目测图
```

## 尚未接线

窗口图标、打包资源与 README 引用都还没接（backlog）——目前只有资产。
