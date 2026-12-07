// export-icons —— 由 assets/brand/aimio-icon.svg 导出多尺寸 PNG 与 Windows .ico
// 依赖：sharp（临时安装，不入库）：npm i --no-save sharp
// 用法：node scripts/export-icons.mjs [--preview]
//   --preview 额外在 tmp/icon-preview.png 生成浅 / 深底各一行的多尺寸目测图
import sharp from 'sharp';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const brand = path.join(root, 'crates/aimio-app/assets/brand');
const svgLarge = await fs.readFile(path.join(brand, 'aimio-icon.svg'));
const svgSmall = await fs.readFile(path.join(brand, 'aimio-icon-small.svg'));
const sizes = [16, 24, 32, 48, 64, 128, 256, 512];
const icoSizes = [16, 24, 32, 48, 64, 128, 256];
// 16–32 用不带整词的小尺寸版，其余用主图标
const smallMax = 32;

await fs.mkdir(path.join(brand, 'png'), { recursive: true });
const png = new Map();
for (const s of sizes) {
  const source = s <= smallMax ? svgSmall : svgLarge;
  const buf = await sharp(source, { density: 384 }).resize(s, s).png().toBuffer();
  png.set(s, buf);
  await fs.writeFile(path.join(brand, 'png', `aimio-icon-${s}.png`), buf);
}

// ICO（Vista+ 允许直接内嵌 PNG）：6 字节头 + 每帧 16 字节目录项 + 图像数据
const header = Buffer.alloc(6);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(icoSizes.length, 4);
const dir = Buffer.alloc(16 * icoSizes.length);
let offset = 6 + dir.length;
icoSizes.forEach((s, i) => {
  const o = i * 16;
  dir.writeUInt8(s >= 256 ? 0 : s, o); // 256 帧按规范写 0
  dir.writeUInt8(s >= 256 ? 0 : s, o + 1);
  dir.writeUInt16LE(1, o + 4);
  dir.writeUInt16LE(32, o + 6);
  dir.writeUInt32LE(png.get(s).length, o + 8);
  dir.writeUInt32LE(offset, o + 12);
  offset += png.get(s).length;
});
await fs.writeFile(
  path.join(brand, 'aimio.ico'),
  Buffer.concat([header, dir, ...icoSizes.map((s) => png.get(s))]),
);

if (process.argv.includes('--preview')) {
  const row = icoSizes;
  const pad = 24, gap = 28, band = 256;
  const width = pad * 2 + row.reduce((a, s) => a + s, 0) + gap * (row.length - 1);
  const layers = [];
  [['#FFFFFF', pad], ['#0B0D10', pad + band + 24]].forEach(([bg, top]) => {
    layers.push({
      input: Buffer.from(
        `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${band}"><rect width="${width}" height="${band}" fill="${bg}"/></svg>`,
      ),
      left: 0,
      top,
    });
    let x = pad;
    for (const s of row) {
      layers.push({ input: png.get(s), left: x, top: top + (band - s) / 2 });
      x += s + gap;
    }
  });
  await fs.mkdir(path.join(root, 'tmp'), { recursive: true });
  await sharp({ create: { width, height: pad * 2 + band * 2 + 24, channels: 4, background: { r: 0, g: 0, b: 0, alpha: 0 } } })
    .composite(layers)
    .png()
    .toFile(path.join(root, 'tmp/icon-preview.png'));
}

console.log(`exported ${sizes.length} PNG + ico (${icoSizes.join('/')})`);
