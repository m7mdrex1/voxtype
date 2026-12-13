// Generates crisp RGBA PNG icons (32x32, 128x128, 256x256) and Windows .ico for VoxType.
import fs from "fs";
import path from "path";
import zlib from "zlib";

const outDir = path.resolve("src-tauri/icons");
fs.mkdirSync(outDir, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makeChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (width * 4 + 1)] = 0;
    rgba.copy(raw, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4);
  }
  const idat = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    makeChunk("IHDR", ihdr),
    makeChunk("IDAT", idat),
    makeChunk("IEND", Buffer.alloc(0)),
  ]);
}

// The Settings mark, using the same five rounded waveform strokes as the Dictation icon.
const bars = [
  { x: 0.26, halfHeight: 0.055 },
  { x: 0.37, halfHeight: 0.138 },
  { x: 0.50, halfHeight: 0.245 },
  { x: 0.63, halfHeight: 0.138 },
  { x: 0.74, halfHeight: 0.055 },
];

function renderIcon(size) {
  const pixels = Buffer.alloc(size * size * 4);
  const center = size / 2;
  const cornerRadius = size * 0.19;
  const edge = size * 0.48 - cornerRadius;
  const borderWidth = Math.max(0.85, size * 0.038);
  const strokeRadius = Math.max(0.56, size * 0.026);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const px = x + 0.5;
      const py = y + 0.5;
      const dx = Math.abs(px - center) - edge;
      const dy = Math.abs(py - center) - edge;
      const boxDistance =
        Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) +
        Math.min(Math.max(dx, dy), 0) -
        cornerRadius;
      const alpha = Math.max(0, Math.min(1, 0.5 - boxDistance));
      if (!alpha) continue;

      const strokeDistance = Math.min(...bars.map(({ x, halfHeight }) => {
        const verticalOffset = Math.max(0, Math.abs(py - center) - halfHeight * size);
        return Math.hypot(px - x * size, verticalOffset) - strokeRadius;
      }));
      const stroke = Math.max(0, Math.min(1, 0.5 - strokeDistance));
      const border = Math.max(0, Math.min(1, boxDistance + borderWidth + 0.5));
      const background = [25, 27, 30];
      const outline = [84, 90, 101];
      const waveform = [219, 224, 233];
      const offset = (y * size + x) * 4;
      for (let channel = 0; channel < 3; channel++) {
        const tile = background[channel] * (1 - border) + outline[channel] * border;
        pixels[offset + channel] = Math.round(tile * (1 - stroke) + waveform[channel] * stroke);
      }
      pixels[offset + 3] = Math.round(alpha * 255);
    }
  }
  return encodePng(size, size, pixels);
}

const png32 = renderIcon(32);
const png128 = renderIcon(128);
const png256 = renderIcon(256);

fs.writeFileSync(path.join(outDir, "32x32.png"), png32);
fs.writeFileSync(path.join(outDir, "128x128.png"), png128);
fs.writeFileSync(path.join(outDir, "icon.png"), png256);

// Build multi-size ICO (PNG-in-ICO, natively supported on Windows Vista+)
const images = [
  { size: 32, data: png32 },
  { size: 16, data: renderIcon(16) },
  { size: 24, data: renderIcon(24) },
  { size: 48, data: renderIcon(48) },
  { size: 128, data: png128 },
  { size: 256, data: png256 },
];
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(images.length, 4);

const entries = [];
let offset = 6 + images.length * 16;
for (const img of images) {
  const e = Buffer.alloc(16);
  e[0] = img.size === 256 ? 0 : img.size;
  e[1] = img.size === 256 ? 0 : img.size;
  e[2] = 0;
  e[3] = 0;
  e.writeUInt16LE(1, 4);
  e.writeUInt16LE(32, 6);
  e.writeUInt32LE(img.data.length, 8);
  e.writeUInt32LE(offset, 12);
  entries.push(e);
  offset += img.data.length;
}
fs.writeFileSync(
  path.join(outDir, "icon.ico"),
  Buffer.concat([header, ...entries, ...images.map((i) => i.data)])
);
console.log("[OK] Generated VoxType PNG & ICO icons in src-tauri/icons/");
