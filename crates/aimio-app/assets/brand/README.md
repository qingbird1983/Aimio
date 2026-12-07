# 品牌图标（brand）

Aimio 的项目图标，**原创几何图形**（非第三方素材），许可随仓库 [LICENSE](../../../../LICENSE)。

## 图形口径

- 512×512 画布，深墨圆角底板 `#12151B`（圆角 96），1px 极淡内描边（白 10% 不透明度）保住深色环境下的轮廓。
- **纸页**：白色直角矩形 + 右上折角（折角面 `#C9D2DC`），代表要读 / 要译的文档。
- **Aimio 字标**：`Segoe UI` 600 打印体，深墨，落在纸面左上。
- **内容线**：纸面中部两条浅灰圆头线（上长下短），表示待读的正文。
- **羽毛笔**：强调蓝 `#42A5F5`（与侧栏 `.md` 文件图标同蓝），一整片羽叶从中右上伸入纸角，中间一条弯曲的白色羽轴。
- 小尺寸（16 / 24 / 32px）用 `aimio-icon-small.svg`：与主版同构图，只去掉字标（整词这个尺度会糊成一块）。

## 文件

| 文件 | 用途 |
|---|---|
| `aimio-icon.svg` | **主图标**（带底板，48px 起），SVG 源 |
| `aimio-icon-small.svg` | 小尺寸版（16 / 24 / 32px），同构图去掉字标 |
| `aimio-mark.svg` | 透明底版（浅色背景用），纸页描深墨边 |
| `png/aimio-icon-{16,24,32,48,64,128,256,512}.png` | 各尺寸位图（16–32 来自 small 版） |
| `aimio.ico` | Windows 图标，内嵌 16 / 24 / 32 / 48 / 64 / 128 / 256 七帧 |

## 重新导出

PNG 与 ICO 是 SVG 的派生产物，改完 SVG 跑：

```bash
npm i --no-save sharp          # 临时依赖，node_modules/ 不入库
node scripts/export-icons.mjs  # 加 --preview 额外生成 tmp/icon-preview.png 目测图
```

> **字体依赖**：字标用 Windows 自带的 `Segoe UI` 渲染。导出要在 Windows 上做；
> 在其他系统上 SVG 会回退到 Arial / 系统无衬线，字形会有细微差异。`--preview` 的目测图可用来核对。

## 尚未接线

窗口图标、打包资源与 README 引用都还没接（backlog）——目前只有资产。
