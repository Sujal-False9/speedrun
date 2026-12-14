// Small PNG helper for comparing Rune renders with the Electron references (Node only).
//
//   node png-tool.cjs px <file.png> x,y [x,y ...]       print RGBA at pixel coordinates
//   node png-tool.cjs bbox <file.png> [alphaMin]        bounding box of pixels with alpha >= alphaMin (default 8)
//   node png-tool.cjs diff <a.png> <b.png> [out.png]     mean/max channel difference; optional diff image
//   node png-tool.cjs row <file.png> y x0 x1            print RGBA along a row
//
// Handles 8-bit RGB/RGBA, non-interlaced (what Electron's capturePage and Rune's --snap write).
'use strict';
const fs = require('fs');
const zlib = require('zlib');

function decode(file) {
  const b = fs.readFileSync(file);
  let o = 8;
  let w, h, depth, type;
  const idat = [];
  while (o < b.length) {
    const len = b.readUInt32BE(o);
    const tag = b.toString('latin1', o + 4, o + 8);
    const data = b.subarray(o + 8, o + 8 + len);
    if (tag === 'IHDR') { w = data.readUInt32BE(0); h = data.readUInt32BE(4); depth = data[8]; type = data[9]; if (data[12]) throw new Error('interlaced PNG'); }
    else if (tag === 'IDAT') idat.push(data);
    o += 12 + len;
  }
  if (depth !== 8 || (type !== 6 && type !== 2)) throw new Error(`unsupported PNG depth ${depth} type ${type}`);
  const bpp = type === 6 ? 4 : 3;
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = w * bpp;
  const out = Buffer.alloc(w * h * 4);
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? line[i - bpp] : 0, up = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
      let v = line[i];
      if (f === 1) v += a; else if (f === 2) v += up; else if (f === 3) v += (a + up) >> 1;
      else if (f === 4) { const p = a + up - c, pa = Math.abs(p - a), pb = Math.abs(p - up), pc = Math.abs(p - c); v += pa <= pb && pa <= pc ? a : pb <= pc ? up : c; }
      line[i] = v & 255;
    }
    for (let x = 0; x < w; x++) {
      const s = x * bpp, d = (y * w + x) * 4;
      out[d] = line[s]; out[d + 1] = line[s + 1]; out[d + 2] = line[s + 2]; out[d + 3] = bpp === 4 ? line[s + 3] : 255;
    }
    prev = line;
  }
  return { w, h, px: out };
}

function encode(w, h, px) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) px.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  const crcTable = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
  const crc = (buf) => { let c = 0xffffffff; for (const x of buf) c = crcTable[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const chunk = (tag, data) => { const len = Buffer.alloc(4); len.writeUInt32BE(data.length); const td = Buffer.concat([Buffer.from(tag, 'latin1'), data]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([len, td, c]); };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

const [cmd, ...args] = process.argv.slice(2);
const at = (img, x, y) => { const i = (y * img.w + x) * 4; return [...img.px.subarray(i, i + 4)]; };
if (cmd === 'px') {
  const img = decode(args[0]);
  for (const p of args.slice(1)) { const [x, y] = p.split(',').map(Number); console.log(`${x},${y}`, at(img, x, y).join(' ')); }
} else if (cmd === 'row') {
  const img = decode(args[0]);
  const [y, x0, x1] = args.slice(1).map(Number);
  for (let x = x0; x <= x1; x++) console.log(x, at(img, x, y).join(' '));
} else if (cmd === 'bbox') {
  const img = decode(args[0]);
  const min = Number(args[1] ?? 8);
  let x0 = img.w, y0 = img.h, x1 = -1, y1 = -1;
  for (let y = 0; y < img.h; y++) for (let x = 0; x < img.w; x++) if (img.px[(y * img.w + x) * 4 + 3] >= min) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
  console.log(`size ${img.w}x${img.h} bbox x ${x0}..${x1} y ${y0}..${y1} (${x1 - x0 + 1}x${y1 - y0 + 1})`);
} else if (cmd === 'diff') {
  const a = decode(args[0]), b = decode(args[1]);
  if (a.w !== b.w || a.h !== b.h) { console.log(`size differs: ${a.w}x${a.h} vs ${b.w}x${b.h}`); process.exit(1); }
  let sum = 0, max = 0, over = 0;
  const out = Buffer.alloc(a.w * a.h * 4);
  for (let i = 0; i < a.w * a.h; i++) {
    let d = 0;
    for (let c = 0; c < 4; c++) d = Math.max(d, Math.abs(a.px[i * 4 + c] - b.px[i * 4 + c]));
    sum += d; max = Math.max(max, d); if (d > 32) over++;
    out[i * 4] = d; out[i * 4 + 1] = d > 32 ? 0 : d; out[i * 4 + 2] = d > 32 ? 0 : d; out[i * 4 + 3] = 255;
  }
  console.log(`mean ${(sum / (a.w * a.h)).toFixed(2)} max ${max} pixels>32 ${over} (${((100 * over) / (a.w * a.h)).toFixed(2)}%)`);
  if (args[2]) fs.writeFileSync(args[2], encode(a.w, a.h, out));
} else {
  console.error('usage: png-tool.cjs px|row|bbox|diff ...');
  process.exit(2);
}
