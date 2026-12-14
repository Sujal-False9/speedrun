// Converts the Electron app's bundled WOFF2 fonts (@fontsource-variable) to TTF, because Rune's
// text system reads TrueType/OpenType but not WOFF2. Node only (zlib has Brotli).
//
//   node crates/focus-ui/scripts/woff2-to-ttf.cjs <in.woff2> <out.ttf>
//
// Implements the W3C WOFF2 decoder (https://www.w3.org/TR/WOFF2/), including the glyf/loca
// transform (section 5). hmtx transforms are not handled (the fontsource files don't use them).
'use strict';
const fs = require('fs');
const zlib = require('zlib');

const KNOWN = ['cmap','head','hhea','hmtx','maxp','name','OS/2','post','cvt ','fpgm','glyf','loca','prep','CFF ','VORG','EBDT','EBLC','gasp','hdmx','kern','LTSH','PCLT','VDMX','vhea','vmtx','BASE','GDEF','GPOS','GSUB','EBSC','JSTF','MATH','CBDT','CBLC','COLR','CPAL','SVG ','sbix','acnt','avar','bdat','bloc','bsln','cvar','fdsc','feat','fmtx','fvar','gvar','hsty','just','lcar','mort','morx','opbd','prop','trak','Zapf','Silf','Glat','Gloc','Feat','Sill'];

class Reader {
  constructor(buf, off = 0) { this.b = buf; this.o = off; }
  u8() { return this.b[this.o++]; }
  u16() { const v = this.b.readUInt16BE(this.o); this.o += 2; return v; }
  i16() { const v = this.b.readInt16BE(this.o); this.o += 2; return v; }
  u32() { const v = this.b.readUInt32BE(this.o); this.o += 4; return v; }
  bytes(n) { const v = this.b.subarray(this.o, this.o + n); this.o += n; return v; }
  base128() {
    let a = 0;
    for (let i = 0; i < 5; i++) {
      const d = this.u8();
      if (i === 0 && d === 0x80) throw new Error('bad UIntBase128');
      a = a * 128 + (d & 0x7f);
      if (!(d & 0x80)) return a;
    }
    throw new Error('UIntBase128 too long');
  }
  u255() {
    const c = this.u8();
    if (c === 253) return this.u16();
    if (c === 255) return this.u8() + 253;
    if (c === 254) return this.u8() + 506;
    return c;
  }
}

function decodeGlyf(data, numGlyphsHint) {
  const r = new Reader(data);
  r.u16(); // reserved
  const optionFlags = r.u16();
  const numGlyphs = r.u16();
  const indexFormat = r.u16();
  const sizes = [];
  for (let i = 0; i < 7; i++) sizes.push(r.u32());
  let off = r.o;
  const streams = sizes.map((n) => { const s = new Reader(data.subarray(off, off + n)); off += n; return s; });
  const [nContourS, nPointsS, flagS, glyphS, compositeS, bboxS, instrS] = streams;
  const overlap = optionFlags & 1 ? data.subarray(off, off + ((numGlyphs + 7) >> 3)) : null;
  const bitmapLen = ((numGlyphs + 31) >> 5) << 2;
  const bboxBitmap = bboxS.bytes(bitmapLen);
  const hasBbox = (i) => (bboxBitmap[i >> 3] & (0x80 >> (i & 7))) !== 0;
  const hasOverlap = (i) => overlap && (overlap[i >> 3] & (0x80 >> (i & 7))) !== 0;

  const glyphs = [];
  for (let g = 0; g < numGlyphs; g++) {
    const nContours = nContourS.i16();
    if (nContours === 0) { glyphs.push(Buffer.alloc(0)); continue; }
    if (nContours > 0) {
      const ends = [];
      let total = 0;
      for (let c = 0; c < nContours; c++) { total += nPointsS.u255(); ends.push(total - 1); }
      const xs = new Array(total), ys = new Array(total), on = new Array(total);
      let x = 0, y = 0;
      for (let p = 0; p < total; p++) {
        let flag = flagS.u8();
        on[p] = !(flag >> 7);
        flag &= 0x7f;
        const ws = (f, v) => (f & 1 ? v : -v);
        let dx, dy;
        if (flag < 10) { dx = 0; dy = ws(flag, ((flag & 14) << 7) + glyphS.u8()); }
        else if (flag < 20) { dx = ws(flag, (((flag - 10) & 14) << 7) + glyphS.u8()); dy = 0; }
        else if (flag < 84) { const b0 = flag - 20, b1 = glyphS.u8(); dx = ws(flag, 1 + (b0 & 0x30) + (b1 >> 4)); dy = ws(flag >> 1, 1 + ((b0 & 0x0c) << 2) + (b1 & 0x0f)); }
        else if (flag < 120) { const b0 = flag - 84, i0 = glyphS.u8(), i1 = glyphS.u8(); dx = ws(flag, 1 + (Math.floor(b0 / 12) << 8) + i0); dy = ws(flag >> 1, 1 + (((b0 % 12) >> 2) << 8) + i1); }
        else if (flag < 124) { const i0 = glyphS.u8(), b2 = glyphS.u8(), i2 = glyphS.u8(); dx = ws(flag, (i0 << 4) + (b2 >> 4)); dy = ws(flag >> 1, ((b2 & 0x0f) << 8) + i2); }
        else { const i0 = glyphS.u8(), i1 = glyphS.u8(), i2 = glyphS.u8(), i3 = glyphS.u8(); dx = ws(flag, (i0 << 8) + i1); dy = ws(flag >> 1, (i2 << 8) + i3); }
        x += dx; y += dy; xs[p] = x; ys[p] = y;
      }
      const instrLen = glyphS.u255();
      const instr = instrS.bytes(instrLen);
      let bbox;
      if (hasBbox(g)) bbox = [bboxS.i16(), bboxS.i16(), bboxS.i16(), bboxS.i16()];
      else bbox = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
      const out = Buffer.alloc(10 + 2 * nContours + 2 + instrLen + total * 5);
      let o = 0;
      o = out.writeInt16BE(nContours, o);
      for (const v of bbox) o = out.writeInt16BE(v, o);
      for (const e of ends) o = out.writeUInt16BE(e, o);
      o = out.writeUInt16BE(instrLen, o);
      instr.copy(out, o); o += instrLen;
      for (let p = 0; p < total; p++) out[o++] = (on[p] ? 1 : 0) | (p === 0 && hasOverlap(g) ? 0x40 : 0);
      let px = 0, py = 0;
      for (let p = 0; p < total; p++) { o = out.writeInt16BE(xs[p] - px, o); px = xs[p]; }
      for (let p = 0; p < total; p++) { o = out.writeInt16BE(ys[p] - py, o); py = ys[p]; }
      glyphs.push(out.subarray(0, o));
      continue;
    }
    // Composite.
    const start = compositeS.o;
    let flags, haveInstr = false;
    do {
      flags = compositeS.u16();
      compositeS.u16();
      compositeS.o += flags & 0x0001 ? 4 : 2;
      if (flags & 0x0008) compositeS.o += 2;
      else if (flags & 0x0040) compositeS.o += 4;
      else if (flags & 0x0080) compositeS.o += 8;
      if (flags & 0x0100) haveInstr = true;
    } while (flags & 0x0020);
    const comp = compositeS.b.subarray(start, compositeS.o);
    const bbox = [bboxS.i16(), bboxS.i16(), bboxS.i16(), bboxS.i16()];
    let instr = Buffer.alloc(0);
    if (haveInstr) instr = instrS.bytes(glyphS.u255());
    const out = Buffer.alloc(10 + comp.length + (haveInstr ? 2 + instr.length : 0));
    let o = out.writeInt16BE(-1, 0);
    for (const v of bbox) o = out.writeInt16BE(v, o);
    comp.copy(out, o); o += comp.length;
    if (haveInstr) { o = out.writeUInt16BE(instr.length, o); instr.copy(out, o); }
    glyphs.push(out);
  }
  if (numGlyphsHint && numGlyphsHint !== numGlyphs) throw new Error('numGlyphs mismatch');
  // Rebuild glyf (4-byte padded) and loca in the font's index format.
  const parts = [];
  const offsets = [0];
  let pos = 0;
  for (const gl of glyphs) {
    const pad = (4 - (gl.length % 4)) % 4;
    parts.push(gl, Buffer.alloc(pad));
    pos += gl.length + pad;
    offsets.push(pos);
  }
  const glyf = Buffer.concat(parts);
  const loca = Buffer.alloc(offsets.length * (indexFormat ? 4 : 2));
  offsets.forEach((v, i) => (indexFormat ? loca.writeUInt32BE(v, i * 4) : loca.writeUInt16BE(v >> 1, i * 2)));
  return { glyf, loca };
}

function checksum(buf) {
  let s = 0;
  const padded = Buffer.concat([buf, Buffer.alloc((4 - (buf.length % 4)) % 4)]);
  for (let i = 0; i < padded.length; i += 4) s = (s + padded.readUInt32BE(i)) >>> 0;
  return s;
}

function convert(woff2) {
  const r = new Reader(woff2);
  if (r.u32() !== 0x774f4632) throw new Error('not a WOFF2 file');
  const flavor = r.u32();
  r.u32(); // length
  const numTables = r.u16();
  r.u16();
  r.u32(); // totalSfntSize
  const totalCompressed = r.u32();
  r.o += 4 + 12 + 8; // major/minor version, meta offset/length/origLength, priv offset/length
  const dir = [];
  for (let i = 0; i < numTables; i++) {
    const f = r.u8();
    const tag = (f & 63) === 63 ? r.bytes(4).toString('latin1') : KNOWN[f & 63];
    const ver = f >> 6;
    const origLength = r.base128();
    const transformed = tag === 'glyf' || tag === 'loca' ? ver === 0 : ver !== 0;
    const length = transformed ? r.base128() : origLength;
    if (transformed && tag === 'hmtx') throw new Error('transformed hmtx is not supported');
    dir.push({ tag, origLength, length, transformed });
  }
  const data = zlib.brotliDecompressSync(woff2.subarray(r.o, r.o + totalCompressed));
  let off = 0;
  const tables = {};
  for (const t of dir) { tables[t.tag] = data.subarray(off, off + t.length); off += t.length; }
  if (tables.glyf && dir.find((t) => t.tag === 'glyf').transformed) {
    const numGlyphs = tables.maxp ? tables.maxp.readUInt16BE(4) : 0;
    const { glyf, loca } = decodeGlyf(tables.glyf, numGlyphs);
    tables.glyf = glyf;
    tables.loca = loca;
  }
  const tags = Object.keys(tables).sort();
  const n = tags.length;
  let es = 0;
  while (1 << (es + 1) <= n) es++;
  const header = Buffer.alloc(12 + 16 * n);
  header.writeUInt32BE(flavor, 0);
  header.writeUInt16BE(n, 4);
  header.writeUInt16BE((1 << es) * 16, 6);
  header.writeUInt16BE(es, 8);
  header.writeUInt16BE(n * 16 - (1 << es) * 16, 10);
  const body = [];
  let pos = header.length;
  tags.forEach((tag, i) => {
    let t = tables[tag];
    if (tag === 'head') { t = Buffer.from(t); t.writeUInt32BE(0, 8); tables.head = t; }
    const rec = 12 + 16 * i;
    header.write(tag, rec, 4, 'latin1');
    header.writeUInt32BE(checksum(t), rec + 4);
    header.writeUInt32BE(pos, rec + 8);
    header.writeUInt32BE(t.length, rec + 12);
    const pad = (4 - (t.length % 4)) % 4;
    body.push(t, Buffer.alloc(pad));
    pos += t.length + pad;
  });
  const font = Buffer.concat([header, ...body]);
  const headAt = header.readUInt32BE(12 + 16 * tags.indexOf('head') + 8);
  font.writeUInt32BE((0xb1b0afba - checksum(font)) >>> 0, headAt + 8);
  return font;
}

const [input, output] = process.argv.slice(2);
if (!input || !output) {
  console.error('usage: woff2-to-ttf.cjs <in.woff2> <out.ttf>');
  process.exit(2);
}
fs.writeFileSync(output, convert(fs.readFileSync(input)));
console.log(`${output}: ${fs.statSync(output).size} bytes`);
