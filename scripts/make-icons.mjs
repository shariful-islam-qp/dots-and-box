// Draws the app icons as PNGs without any dependencies. Run: node scripts/make-icons.mjs
import { mkdirSync, writeFileSync } from 'node:fs';
import { crc32, deflateSync } from 'node:zlib';

const OUT = new URL('../public/icons/', import.meta.url);
const BG = [15, 23, 42];
const DOT_COLOR = [241, 245, 249];
const BLUE = [96, 165, 250];
const ORANGE = [251, 146, 60];
const SAMPLES = 4; // per axis, for smooth edges

// Artwork stays inside the central 80% circle, so Android can mask it safely.
const LOW = 0.28;
const HIGH = 0.72;
const STROKE = 0.026;
const DOT = 0.052;
const INSET = 0.12;

function segmentDistance(px, py, ax, ay, bx, by) {
  const dx = bx - ax;
  const dy = by - ay;
  const t = ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy);
  const c = Math.min(1, Math.max(0, t));
  return Math.hypot(px - ax - c * dx, py - ay - c * dy);
}

// A claimed box: four dots, two lines from each player and a blue diagonal.
function colorAt(x, y) {
  const near = (...segment) => segmentDistance(x, y, ...segment) <= STROKE;
  const isDot = [LOW, HIGH].some((dx) =>
    [LOW, HIGH].some((dy) => Math.hypot(x - dx, y - dy) <= DOT),
  );
  if (isDot) return DOT_COLOR;
  if (near(LOW, LOW, HIGH, LOW) || near(LOW, LOW, LOW, HIGH)) return BLUE;
  if (near(LOW, HIGH, HIGH, HIGH) || near(HIGH, LOW, HIGH, HIGH)) return ORANGE;
  return near(LOW + INSET, HIGH - INSET, HIGH - INSET, LOW + INSET) ? BLUE : BG;
}

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data]);
  const out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length, 0);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
}

function png(size) {
  const stride = size * 3 + 1; // leading filter byte per row, then RGB
  const raw = Buffer.alloc(stride * size);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const sum = [0, 0, 0];
      for (let s = 0; s < SAMPLES * SAMPLES; s++) {
        const sx = (x + ((s % SAMPLES) + 0.5) / SAMPLES) / size;
        const sy = (y + (Math.floor(s / SAMPLES) + 0.5) / SAMPLES) / size;
        colorAt(sx, sy).forEach((v, i) => (sum[i] += v));
      }
      sum.forEach((v, i) => {
        raw[y * stride + 1 + x * 3 + i] = Math.round(v / SAMPLES ** 2);
      });
    }
  }

  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header.set([8, 2, 0, 0, 0], 8); // 8-bit RGB
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

mkdirSync(OUT, { recursive: true });
for (const [name, size] of [
  ['icon-192.png', 192],
  ['icon-512.png', 512],
  ['apple-touch-icon.png', 180],
]) {
  writeFileSync(new URL(name, OUT), png(size));
  console.log(`wrote ${name}`);
}
