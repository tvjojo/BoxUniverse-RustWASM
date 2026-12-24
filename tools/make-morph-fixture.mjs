// Generate the repository's own morph-target glTF fixture (no external asset).
//
// MorphBar.glb is a 4×4 vertex grid with two morph targets:
//   * Wave  — pushes Z out in the middle (with matching normal deltas)
//   * Pinch — narrows the top rows in X
//
// The mesh declares default weights [0, 0]; the first node overrides them with
// [0.35, 0] to cover both weight sources. A two-second "Morph" clip animates
// the weights back and forth between the two targets.
//
// Run from the repository root:
//   node tools/make-morph-fixture.mjs
//
// The output is copied to both the loader test fixtures and the demo asset
// folder so unit tests and the browser demo share one file.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const ROOT = join(dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')), '..');

const COLUMNS = 4;
const ROWS = 4;
const WIDTH = 1.4;
const HEIGHT = 1.6;
const WAVE_HEIGHT = 0.5;
const PINCH = 0.45;

const vertexCount = COLUMNS * ROWS;
const positions = [];
const normals = [];
const uvs = [];
const wavePositions = [];
const waveNormals = [];
const pinchPositions = [];

for (let row = 0; row < ROWS; row += 1) {
  const v = row / (ROWS - 1);
  for (let column = 0; column < COLUMNS; column += 1) {
    const u = column / (COLUMNS - 1);
    const x = (u - 0.5) * WIDTH;
    const y = (v - 0.5) * HEIGHT;
    positions.push([x, y, 0]);
    normals.push([0, 0, 1]);
    uvs.push([u, 1 - v]);

    // Wave: z = A·sin(πu)·sin(πv); normals from the analytic gradient.
    const phase = Math.PI * u;
    const phaseV = Math.PI * v;
    const z = WAVE_HEIGHT * Math.sin(phase) * Math.sin(phaseV);
    const dzdx = (WAVE_HEIGHT * Math.PI / WIDTH) * Math.cos(phase) * Math.sin(phaseV);
    const dzdy = (WAVE_HEIGHT * Math.PI / HEIGHT) * Math.sin(phase) * Math.cos(phaseV);
    const length = Math.hypot(-dzdx, -dzdy, 1);
    wavePositions.push([0, 0, z]);
    waveNormals.push([-dzdx / length, -dzdy / length, 1 / length - 1]);

    // Pinch: shrink X towards the centre as v grows.
    pinchPositions.push([-PINCH * v * x, 0, 0]);
  }
}

const indices = [];
for (let row = 0; row < ROWS - 1; row += 1) {
  for (let column = 0; column < COLUMNS - 1; column += 1) {
    const a = row * COLUMNS + column;
    const b = a + 1;
    const c = a + COLUMNS;
    const d = c + 1;
    // CCW seen from +Z.
    indices.push(a, b, d, a, d, c);
  }
}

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

const positionView = addView(f32(flatten(positions)), 34962);
const positionAccessor = addAccessor(positionView, 5126, vertexCount, 'VEC3', {
  min: [-WIDTH / 2, -HEIGHT / 2, 0],
  max: [WIDTH / 2, HEIGHT / 2, 0],
});
const normalView = addView(f32(flatten(normals)), 34962);
const normalAccessor = addAccessor(normalView, 5126, vertexCount, 'VEC3');
const uvView = addView(f32(flatten(uvs)), 34962);
const uvAccessor = addAccessor(uvView, 5126, vertexCount, 'VEC2');
const indexView = addView(u16(indices), 34963);
const indexAccessor = addAccessor(indexView, 5123, indices.length, 'SCALAR');

const wavePositionView = addView(f32(flatten(wavePositions)), 34962);
const wavePositionAccessor = addAccessor(wavePositionView, 5126, vertexCount, 'VEC3');
const waveNormalView = addView(f32(flatten(waveNormals)), 34962);
const waveNormalAccessor = addAccessor(waveNormalView, 5126, vertexCount, 'VEC3');
// Tangent deltas are parsed even though the CPU blend only consumes position
// and normal deltas; this keeps the TANGENT decode path covered.
const waveTangents = Array.from({ length: vertexCount }, () => [0, 0, 0]);
const waveTangentView = addView(f32(flatten(waveTangents)), 34962);
const waveTangentAccessor = addAccessor(waveTangentView, 5126, vertexCount, 'VEC3');
const pinchPositionView = addView(f32(flatten(pinchPositions)), 34962);
const pinchPositionAccessor = addAccessor(pinchPositionView, 5126, vertexCount, 'VEC3');

const animationTimes = [0, 0.5, 1, 1.5, 2];
const animationWeights = [
  0, 0,
  1, 0,
  0, 1,
  1, 0,
  0, 0,
];
const animationInputView = addView(f32(animationTimes));
const animationInputAccessor = addAccessor(animationInputView, 5126, animationTimes.length, 'SCALAR', {
  min: [0],
  max: [2],
});
const animationOutputView = addView(f32(animationWeights));
const animationOutputAccessor = addAccessor(
  animationOutputView,
  5126,
  animationTimes.length,
  'VEC2',
);

const gltf = {
  asset: { version: '2.0', generator: 'BoxEngine fixture generator' },
  scene: 0,
  scenes: [{ name: 'MorphBar', nodes: [0, 1] }],
  nodes: [
    // Node weights override the mesh defaults.
    { name: 'MorphBar', mesh: 0, weights: [0.35, 0] },
    // Inherits mesh.weights [0, 0], so it renders flat.
    { name: 'MorphBarFlat', mesh: 0, translation: [0, 0, -1.2] },
  ],
  meshes: [
    {
      name: 'MorphBarMesh',
      weights: [0, 0],
      primitives: [
        {
          attributes: {
            POSITION: positionAccessor,
            NORMAL: normalAccessor,
            TEXCOORD_0: uvAccessor,
          },
          indices: indexAccessor,
          material: 0,
          mode: 4,
          targets: [
            {
              POSITION: wavePositionAccessor,
              NORMAL: waveNormalAccessor,
              TANGENT: waveTangentAccessor,
            },
            { POSITION: pinchPositionAccessor },
          ],
        },
      ],
    },
  ],
  materials: [
    {
      name: 'MorphTeal',
      pbrMetallicRoughness: {
        baseColorFactor: [0.16, 0.72, 0.66, 1],
        metallicFactor: 0,
        roughnessFactor: 0.45,
      },
    },
  ],
  animations: [
    {
      name: 'Morph',
      samplers: [
        {
          input: animationInputAccessor,
          output: animationOutputAccessor,
          interpolation: 'LINEAR',
        },
      ],
      channels: [{ sampler: 0, target: { node: 0, path: 'weights' } }],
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
  join(ROOT, 'crates/boxengine-loader/tests/fixtures/gltf/MorphBar.glb'),
  join(ROOT, 'examples/rust/assets/MorphBar.glb'),
];
mkdirSync(dirname(outputs[0]), { recursive: true });
mkdirSync(dirname(outputs[1]), { recursive: true });
writeFileSync(outputs[0], glb);
writeFileSync(outputs[1], glb);
console.log(`wrote ${outputs[0]} (${glb.length} bytes)`);
console.log(`wrote ${outputs[1]} (${glb.length} bytes)`);