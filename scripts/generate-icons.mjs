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

function renderIcon(size) {
  const buf = Buffer.alloc(size * size * 4);
  const s = size;
  const cx = s * 0.5;
  const pad = s * 0.06;
  const rad = s * 0.26;

  for (let y = 0; y < s; y++) {
    for (let x = 0; x < s; x++) {
      const px = x + 0.5;
      const py = y + 0.5;

      // Signed distance to rounded square background
      const qx = Math.abs(px - cx) - (s * 0.5 - pad - rad);
      const qy = Math.abs(py - cx) - (s * 0.5 - pad - rad);
      const distBg =
        Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) +
        Math.min(Math.max(qx, qy), 0) -
        rad;

      if (distBg > 0.75) continue;
      const bgAlpha = Math.max(0, Math.min(1, 0.75 - distBg));

      // Indigo gradient (#6366F1 -> #4338CA)
      const t = (px + py) / (2 * s);
      let r = Math.round(99 * (1 - t) + 67 * t);
      let g = Math.round(102 * (1 - t) + 56 * t);
      let b = Math.round(241 * (1 - t) + 202 * t);

      // White microphone capsule + cradle + stem
      const dx = px - cx;
      const micW = s * 0.115;
      const micTop = s * 0.30;
      const micBot = s * 0.48;
      const clampedY = Math.max(micTop, Math.min(micBot, py));
      const dCapsule = Math.hypot(dx, py - clampedY) - micW;

      const arcCy = s * 0.47;
      const arcR = s * 0.205;
      const arcThick = Math.max(1.2, s * 0.036);
      const dArc =
        py >= arcCy - s * 0.02
          ? Math.abs(Math.hypot(dx, py - arcCy) - arcR) - arcThick
          : 999;

      const dStem =
        py >= arcCy + arcR - arcThick && py <= s * 0.78
          ? Math.abs(dx) - arcThick
          : 999;
      const dBase =
        Math.abs(py - s * 0.78) <= arcThick && Math.abs(dx) <= s * 0.14
          ? 0
          : 999;

      const dFg = Math.min(dCapsule, dArc, dStem, dBase);
      if (dFg < 0.8) {
        const fgA = Math.max(0, Math.min(1, 0.8 - dFg));
        r = Math.round(r * (1 - fgA) + 255 * fgA);
        g = Math.round(g * (1 - fgA) + 255 * fgA);
        b = Math.round(b * (1 - fgA) + 255 * fgA);
      }

      const idx = (y * s + x) * 4;
      buf[idx] = r;
      buf[idx + 1] = g;
      buf[idx + 2] = b;
      buf[idx + 3] = Math.round(bgAlpha * 255);
    }
  }
  return encodePng(size, size, buf);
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
