// Generate a denser, repository-owned skinned fixture for the P2-B4 crowd
// benchmark: a 20 x 50 vertex blade (980 vertices / 1,824 triangles) driven by
// the same two-bone rig and Bend/Sway clips as RiggedBar.
//
// Run from the repository root:
//   node tools/make-rigged-crowd-fixture.mjs
//
// The output is demo-only; the small RiggedBar.glb remains the loader fixture.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUTPUT = join(ROOT, 'examples/rust/assets/RiggedCrowd.glb');

const COLS = 19; // 20 vertices across
const ROWS = 48; // 49 vertices down
const WIDTH = 0.5;
const HEIGHT = 2.0;
const SEAM = 1.0;

const positions = [];
const normals = [];
const uvs = [];
const joints = [];
const weights = [];
const indices = [];

for (let row = 0; row <= ROWS; row += 1) {
  const v = row / ROWS;
  const y = v * HEIGHT;
  // Smooth hand-off between the root and child joint around the seam.
  const blend = Math.max(0, Math.min(1, (y - (SEAM - 0.35)) / 0.7));
  for (let col = 0; col <= COLS; col += 1) {
    const u = col / COLS;
    positions.push([(u - 0.5) * WIDTH, y, 0]);
    normals.push([0, 0, 1]);
    uvs.push([u, 1 - v]);
    joints.push([1, 0, 0, 0]);
    weights.push([1 - blend, blend, 0, 0]);
  }
}

const stride = COLS + 1;
for (let row = 0; row < ROWS; row += 1) {
  for (let col = 0; col < COLS; col += 1) {
    const a = row * stride + col;
    const b = a + 1;
    const c = a + stride;
    const d = c + 1;
    indices.push(a, b, d, a, d, c);
  }
}

const pad4 = (n) => (n + 3) & ~3;
const f32 = (values) => {
  const buffer = Buffer.alloc(values.length * 4);
  values.forEach((value, index) => buffer.writeFloatLE(value, index * 4));
  return buffer;
};
const u16 = (values) => {
  const buffer = Buffer.alloc(values.length * 2);
  values.forEach((value, index) => buffer.writeUInt16LE(value, index * 2));
  return buffer;
};

const parts = [];
let byteLength = 0;
const bufferViews = [];
const accessors = [];

function addView(bytes, target) {
  const byteOffset = byteLength;
  parts.push(bytes);
  byteLength += bytes.length;
  const padding = pad4(byteLength) - byteLength;
  if (padding > 0) {
    parts.push(Buffer.alloc(padding));
    byteLength += padding;
  }
  const view = { buffer: 0, byteOffset, byteLength: bytes.length };
  if (target) view.target = target;
  bufferViews.push(view);
  return bufferViews.length - 1;
}

function addAccessor(view, componentType, count, type, extra = {}) {
  accessors.push({ bufferView: view, componentType, count, type, ...extra });
  return accessors.length - 1;
}

const flatten = (rows) => rows.flat();
const vertexCount = positions.length;

const positionAccessor = addAccessor(
  addView(f32(flatten(positions)), 34962),
  5126,
  vertexCount,
  'VEC3',
  { min: [-WIDTH / 2, 0, 0], max: [WIDTH / 2, HEIGHT, 0] },
);
const normalAccessor = addAccessor(addView(f32(flatten(normals)), 34962), 5126, vertexCount, 'VEC3');
const uvAccessor = addAccessor(addView(f32(flatten(uvs)), 34962), 5126, vertexCount, 'VEC2');
const jointAccessor = addAccessor(addView(u16(flatten(joints)), 34962), 5123, vertexCount, 'VEC4');
const weightAccessor = addAccessor(addView(f32(flatten(weights)), 34962), 5126, vertexCount, 'VEC4');
const indexAccessor = addAccessor(
  addView(u16(indices), 34963),
  5123,
  indices.length,
  'SCALAR',
);

const inverseBind = [
  1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1,
  1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -1, 0, 1,
];
const inverseBindAccessor = addAccessor(addView(f32(inverseBind)), 5126, 2, 'MAT4');

const times = [0, 0.5, 1];
const bend = [0, 0, 0, 1, 0, 0, Math.sin(0.45), Math.cos(0.45), 0, 0, 0, 1];
const sway = [0, 0, 0, 1, 0, Math.sin(0.4), 0, Math.cos(0.4), 0, 0, 0, 1];
const timeAccessor = addAccessor(addView(f32(times)), 5126, times.length, 'SCALAR', {
  min: [0],
  max: [1],
});
const bendAccessor = addAccessor(addView(f32(bend)), 5126, 3, 'VEC4');
const swayAccessor = addAccessor(addView(f32(sway)), 5126, 3, 'VEC4');

const gltf = {
  asset: { version: '2.0', generator: 'BoxEngine crowd fixture generator' },
  scene: 0,
  scenes: [{ name: 'RiggedCrowd', nodes: [0, 1] }],
  nodes: [
    { name: 'Blade', mesh: 0, skin: 0 },
    { name: 'Root', children: [2] },
    { name: 'Bone', translation: [0, SEAM, 0] },
  ],
  meshes: [
    {
      name: 'BladeMesh',
      primitives: [
        {
          attributes: {
            POSITION: positionAccessor,
            NORMAL: normalAccessor,
            TEXCOORD_0: uvAccessor,
            JOINTS_0: jointAccessor,
            WEIGHTS_0: weightAccessor,
          },
          indices: indexAccessor,
          material: 0,
          mode: 4,
        },
      ],
    },
  ],
  skins: [
    {
      name: 'BladeSkin',
      joints: [1, 2],
      inverseBindMatrices: inverseBindAccessor,
      skeleton: 1,
    },
  ],
  materials: [
    {
      name: 'BladePale',
      pbrMetallicRoughness: {
        baseColorFactor: [0.92, 0.92, 0.96, 1],
        metallicFactor: 0,
        roughnessFactor: 0.58,
      },
    },
  ],
  animations: [
    {
      name: 'Bend',
      samplers: [{ input: timeAccessor, output: bendAccessor, interpolation: 'LINEAR' }],
      channels: [{ sampler: 0, target: { node: 2, path: 'rotation' } }],
    },
    {
      name: 'Sway',
      samplers: [{ input: timeAccessor, output: swayAccessor, interpolation: 'LINEAR' }],
      channels: [{ sampler: 0, target: { node: 2, path: 'rotation' } }],
    },
  ],
  accessors,
  bufferViews,
  buffers: [{ byteLength }],
};

const json = Buffer.from(JSON.stringify(gltf), 'utf8');
const jsonPadded = Buffer.alloc(pad4(json.length), 0x20);
json.copy(jsonPadded);
const bin = Buffer.concat(parts);
const binPadded = Buffer.alloc(pad4(bin.length));
bin.copy(binPadded);

const header = Buffer.alloc(12);
header.writeUInt32LE(0x46546c67, 0);
header.writeUInt32LE(2, 4);
header.writeUInt32LE(12 + 8 + jsonPadded.length + 8 + binPadded.length, 8);

const jsonHeader = Buffer.alloc(8);
jsonHeader.writeUInt32LE(jsonPadded.length, 0);
jsonHeader.writeUInt32LE(0x4e4f534a, 4);

const binHeader = Buffer.alloc(8);
binHeader.writeUInt32LE(binPadded.length, 0);
binHeader.writeUInt32LE(0x004e4942, 4);

const glb = Buffer.concat([header, jsonHeader, jsonPadded, binHeader, binPadded]);
mkdirSync(dirname(OUTPUT), { recursive: true });
writeFileSync(OUTPUT, glb);
console.log(
  `wrote ${OUTPUT} (${glb.length} bytes, ${vertexCount} vertices, ${indices.length / 3} triangles)`,
);
