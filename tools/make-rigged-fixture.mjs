// Generate the repository's own skinned glTF fixture (no external asset).
//
// RiggedBar.glb is a two-bone, eight-vertex bar:
//   * bottom / middle rows weighted to joint 0 (root, at y=0)
//   * middle / top rows weighted to joint 1 (child, at y=1)
//   * two one-second clips: Bend (rotate around +Z) and Sway (around +Y)
//
// Run from the repository root:
//   node tools/make-rigged-fixture.mjs
//
// The output is copied to both the loader test fixtures and the demo asset
// folder so unit tests and the browser demo share one file.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const ROOT = join(dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')), '..');

const V = {
  positions: [
    [-0.25, 0, 0], [0.25, 0, 0],
    [-0.25, 1, 0], [0.25, 1, 0],
    [-0.25, 1, 0], [0.25, 1, 0],
    [-0.25, 2, 0], [0.25, 2, 0],
  ],
  normals: Array.from({ length: 8 }, () => [0, 0, 1]),
  uvs: [
    [0, 1], [1, 1], [0, 0.5], [1, 0.5],
    [0, 0.5], [1, 0.5], [0, 0], [1, 0],
  ],
  joints: [
    [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0],
    [1, 0, 0, 0], [1, 0, 0, 0], [1, 0, 0, 0], [1, 0, 0, 0],
  ],
  weights: Array.from({ length: 8 }, () => [1, 0, 0, 0]),
  indices: [0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4, 4, 5, 7, 4, 7, 6],
  // Column-major MAT4: root identity, child world is translate(0, 1, 0).
  inverseBind: [
    1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1,
    1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -1, 0, 1,
  ],
  animationTimes: [0, 0.5, 1],
  animationRotations: [
    0, 0, 0, 1,
    0, 0, Math.sin(0.3), Math.cos(0.3),
    0, 0, 0, 1,
  ],
  swayRotations: [
    0, 0, 0, 1,
    0, Math.sin(0.35), 0, Math.cos(0.35),
    0, 0, 0, 1,
  ],
};

const pad4 = (n) => (n + 3) & ~3;

/** Append one tightly packed bufferView and return its byte offset. */
function makeBuilder() {
  const parts = [];
  let length = 0;
  return {
    add(bytes) {
      const offset = length;
      parts.push(bytes);
      length += bytes.length;
      const padding = pad4(length) - length;
      if (padding > 0) {
        parts.push(Buffer.alloc(padding));
        length += padding;
      }
      return offset;
    },
    finish() {
      return Buffer.concat(parts);
    },
    get length() {
      return length;
    },
  };
}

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

const flatten = (rows) => rows.flat();
const bar = makeBuilder();
const bufferViews = [];
const accessors = [];

function addView(bytes, target) {
  const byteOffset = bar.add(bytes);
  const view = { buffer: 0, byteOffset, byteLength: bytes.length };
  if (target) view.target = target;
  bufferViews.push(view);
  return bufferViews.length - 1;
}

function addAccessor(view, componentType, count, type, extra = {}) {
  accessors.push({
    bufferView: view,
    componentType,
    count,
    type,
    ...extra,
  });
  return accessors.length - 1;
}

const positionView = addView(f32(flatten(V.positions)), 34962);
const positionAccessor = addAccessor(positionView, 5126, 8, 'VEC3', {
  min: [-0.25, 0, 0],
  max: [0.25, 2, 0],
});
const normalView = addView(f32(flatten(V.normals)), 34962);
const normalAccessor = addAccessor(normalView, 5126, 8, 'VEC3');
const uvView = addView(f32(flatten(V.uvs)), 34962);
const uvAccessor = addAccessor(uvView, 5126, 8, 'VEC2');
const jointView = addView(u16(flatten(V.joints)), 34962);
const jointAccessor = addAccessor(jointView, 5123, 8, 'VEC4');
const weightView = addView(f32(flatten(V.weights)), 34962);
const weightAccessor = addAccessor(weightView, 5126, 8, 'VEC4');
const indexView = addView(u16(V.indices), 34963);
const indexAccessor = addAccessor(indexView, 5123, V.indices.length, 'SCALAR');
const inverseBindView = addView(f32(V.inverseBind));
const inverseBindAccessor = addAccessor(inverseBindView, 5126, 2, 'MAT4');
const animationInputView = addView(f32(V.animationTimes));
const animationInputAccessor = addAccessor(animationInputView, 5126, 3, 'SCALAR', {
  min: [0],
  max: [1],
});
const animationOutputView = addView(f32(V.animationRotations));
const animationOutputAccessor = addAccessor(animationOutputView, 5126, 3, 'VEC4');
const swayOutputView = addView(f32(V.swayRotations));
const swayOutputAccessor = addAccessor(swayOutputView, 5126, 3, 'VEC4');

const gltf = {
  asset: { version: '2.0', generator: 'BoxEngine fixture generator' },
  scene: 0,
  scenes: [{ name: 'RiggedBar', nodes: [0, 1] }],
  nodes: [
    { name: 'Bar', mesh: 0, skin: 0 },
    { name: 'Root', children: [2] },
    { name: 'Bone', translation: [0, 1, 0] },
  ],
  meshes: [
    {
      name: 'BarMesh',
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
      name: 'BarSkin',
      joints: [1, 2],
      inverseBindMatrices: inverseBindAccessor,
      skeleton: 1,
    },
  ],
  materials: [
    {
      name: 'BarOrange',
      pbrMetallicRoughness: {
        baseColorFactor: [0.92, 0.42, 0.12, 1],
        metallicFactor: 0,
        roughnessFactor: 0.55,
      },
    },
  ],
  animations: [
    {
      name: 'Bend',
      samplers: [
        {
          input: animationInputAccessor,
          output: animationOutputAccessor,
          interpolation: 'LINEAR',
        },
      ],
      channels: [{ sampler: 0, target: { node: 2, path: 'rotation' } }],
    },
    {
      name: 'Sway',
      samplers: [
        {
          input: animationInputAccessor,
          output: swayOutputAccessor,
          interpolation: 'LINEAR',
        },
      ],
      channels: [{ sampler: 0, target: { node: 2, path: 'rotation' } }],
    },
  ],
  accessors,
  bufferViews,
  buffers: [{ byteLength: bar.length }],
};

const json = Buffer.from(JSON.stringify(gltf), 'utf8');
const jsonPadded = Buffer.alloc(pad4(json.length), 0x20);
json.copy(jsonPadded);
const bin = bar.finish();
const binPadded = Buffer.alloc(pad4(bin.length));
bin.copy(binPadded);

const header = Buffer.alloc(12);
header.writeUInt32LE(0x46546c67, 0); // glTF
header.writeUInt32LE(2, 4);
header.writeUInt32LE(12 + 8 + jsonPadded.length + 8 + binPadded.length, 8);

const jsonHeader = Buffer.alloc(8);
jsonHeader.writeUInt32LE(jsonPadded.length, 0);
jsonHeader.writeUInt32LE(0x4e4f534a, 4); // JSON

const binHeader = Buffer.alloc(8);
binHeader.writeUInt32LE(binPadded.length, 0);
binHeader.writeUInt32LE(0x004e4942, 4); // BIN

const glb = Buffer.concat([header, jsonHeader, jsonPadded, binHeader, binPadded]);

const outputs = [
  join(ROOT, 'crates/boxengine-loader/tests/fixtures/gltf/RiggedBar.glb'),
  join(ROOT, 'examples/rust/assets/RiggedBar.glb'),
];
mkdirSync(dirname(outputs[0]), { recursive: true });
mkdirSync(dirname(outputs[1]), { recursive: true });
writeFileSync(outputs[0], glb);
writeFileSync(outputs[1], glb);
console.log(`wrote ${outputs[0]} (${glb.length} bytes)`);
console.log(`wrote ${outputs[1]} (${glb.length} bytes)`);
