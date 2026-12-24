/**
 * Deterministic fixture generator for the `.boxscene` texture demo.
 *
 * Writes `examples/rust/assets/boxscene-checker.png` (64x64 RGBA): an opaque
 * orange/blue checkerboard with a 10px transparent border, so the demo can
 * prove both `material.map` and `alphaTest` (cutout) in one page.
 *
 * Usage:
 *   node tools/make-boxscene-texture.mjs
 *   node tools/make-boxscene-texture.mjs --check   # fail when stale
 *
 * The PNG is committed; the generator exists so the fixture can be rebuilt
 * byte-for-byte without external assets or network access.
 */

import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const outPath = path.join(repoRoot, 'examples', 'rust', 'assets', 'boxscene-checker.png');

const SIZE = 64;
const CELL = 8;
const BORDER = 10;
const COLORS = [
  [255, 154, 77, 255], // orange
  [61, 123, 217, 255], // blue
];

/**
 * zlib stream using only stored (uncompressed) deflate blocks.
 *
 * `zlib.deflateSync` output can differ between zlib builds/versions, which
 * would make `--check` fail on another machine. Stored blocks + a hand-written
 * adler32 are byte-identical everywhere.
 */
function zlibStored(raw) {
  const blocks = [];
  const MAX = 65535;
  for (let offset = 0; offset < raw.length; offset += MAX) {
    const end = Math.min(offset + MAX, raw.length);
    const final = end === raw.length ? 1 : 0;
    const header = Buffer.alloc(5);
    header[0] = final;
    header.writeUInt16LE(end - offset, 1);
    header.writeUInt16LE(~(end - offset) & 0xffff, 3);
    blocks.push(header, raw.subarray(offset, end));
  }
  let a = 1;
  let b = 0;
  for (const byte of raw) {
    a = (a + byte) % 65521;
    b = (b + a) % 65521;
  }
  const adler = Buffer.alloc(4);
  adler.writeUInt32BE(((b << 16) | a) >>> 0, 0);
  return Buffer.concat([Buffer.from([0x78, 0x01]), ...blocks, adler]);
}

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const typeBytes = Buffer.from(type, 'ascii');
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBytes, data])), 0);
  return Buffer.concat([length, typeBytes, data, crc]);
}

function makePng() {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(SIZE, 0);
  ihdr.writeUInt32BE(SIZE, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const raw = Buffer.alloc((SIZE * 4 + 1) * SIZE);
  let offset = 0;
  for (let y = 0; y < SIZE; y += 1) {
    raw[offset++] = 0; // filter: none
    for (let x = 0; x < SIZE; x += 1) {
      const border = x < BORDER || x >= SIZE - BORDER || y < BORDER || y >= SIZE - BORDER;
      const checker = ((x / CELL) | 0) + ((y / CELL) | 0);
      const [r, g, b, a] = COLORS[checker % 2];
      raw[offset++] = r;
      raw[offset++] = g;
      raw[offset++] = b;
      raw[offset++] = border ? 0 : a;
    }
  }

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlibStored(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

const png = makePng();
const check = process.argv.includes('--check');
const existing = fs.existsSync(outPath) ? fs.readFileSync(outPath) : null;

if (check) {
  if (!existing || !existing.equals(png)) {
    console.error('boxscene texture fixture is stale; run node tools/make-boxscene-texture.mjs');
    process.exit(1);
  }
  console.log(`OK boxscene texture fixture (${png.length} bytes)`);
} else {
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, png);
  console.log(
    `wrote ${path.relative(repoRoot, outPath).replaceAll('\\', '/')} (${png.length} bytes)`,
  );
}
console.log(`sha256 ${createHash('sha256').update(png).digest('hex')}`);
