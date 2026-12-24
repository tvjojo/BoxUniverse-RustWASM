/**
 * `boxengine create --template game|showcase` project starters.
 *
 * `basic` (the original `.boxscene` starter) stays in `index.ts`; this module
 * holds the playable `game` template (compat renderer + `@boxuniverse/boxengine/game`
 * runtime) and the `showcase` template (PBR, shadows, orbit camera and GPU
 * instancing). Generated files only import the published package subpaths, so a
 * scaffolded project runs as-is after `npm install`.
 */

import type { ScaffoldFile } from './index.js';

const ENGINE = '@boxuniverse/boxengine';

/** Project templates accepted by `boxengine create --template`. */
export type ScaffoldTemplate = 'basic' | 'game' | 'showcase';

/** Every template name, in help order. */
export const SCAFFOLD_TEMPLATES: readonly ScaffoldTemplate[] = ['basic', 'game', 'showcase'];

/** Narrow an arbitrary CLI flag value to a known template name. */
export function isScaffoldTemplate(value: string): value is ScaffoldTemplate {
  return (SCAFFOLD_TEMPLATES as readonly string[]).includes(value);
}

function packageJson(name: string, version: string, scripts: Record<string, string>): string {
  return `${JSON.stringify(
    {
      name,
      version: '0.1.0',
      private: true,
      type: 'module',
      scripts,
      dependencies: { [ENGINE]: `^${version}` },
    },
    null,
    2,
  )}\n`;
}

function gameHtml(name: string): string {
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${name}</title>
<style>
  html, body { margin: 0; height: 100%; overflow: hidden; background: #070b14; color: #e8eefc; font-family: system-ui, -apple-system, 'Segoe UI', sans-serif; }
  canvas { display: block; width: 100vw; height: 100vh; touch-action: none; }
  #hud { position: fixed; left: 14px; top: 14px; padding: 10px 14px; border-radius: 10px; background: rgba(6, 10, 20, 0.72); border: 1px solid rgba(130, 160, 255, 0.22); font: 13px/1.6 ui-monospace, 'Cascadia Mono', Consolas, monospace; white-space: pre; pointer-events: none; }
  #hint { position: fixed; left: 50%; bottom: 16px; transform: translateX(-50%); color: #8ea2c6; font-size: 13px; pointer-events: none; }
</style>
</head>
<body>
<canvas id="stage"></canvas>
<div id="hud">loading…</div>
<div id="hint">WASD / Arrows move · collect every orb · P pause · R restart</div>
<script type="module" src="./main.js"></script>
</body>
</html>
`;
}

function gameMain(): string {
  return `import init, { BoxEngineWasm } from '@boxuniverse/boxengine/wasm';
import {
  AmbientLight,
  Color,
  DirectionalLight,
  Mesh,
  MeshStandardMaterial,
  PerspectiveCamera,
  Scene,
  WebGLRenderer,
  setEngineFactory,
} from '@boxuniverse/boxengine/compat';
import {
  ActionInput,
  FollowCamera,
  GameLoop,
  GameSession,
  KinematicCharacter,
  SaveStore,
} from '@boxuniverse/boxengine/game';

await init();
setEngineFactory((canvas) => {
  const engine = new BoxEngineWasm(canvas.id);
  window.__boxengine = engine;
  return engine;
});

// --- renderer / scene / camera ------------------------------------------
const renderer = new WebGLRenderer({ canvas: '#stage', antialias: true });
renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
renderer.setClearColor(0x070b14);
renderer.shadowMap.enabled = true;

const scene = new Scene();
scene.background = new Color(0x070b14);
const camera = new PerspectiveCamera(50, 1, 0.1, 120);

function resize() {
  const width = window.innerWidth;
  const height = window.innerHeight;
  renderer.setSize(width, height);
  camera.aspect = width / height;
  camera.updateProjectionMatrix();
}
window.addEventListener('resize', resize);
resize();

// --- lights --------------------------------------------------------------
scene.add(new AmbientLight(0x8ea8d8, 0.45));
const sun = new DirectionalLight(0xfff0d0, 2.2);
sun.name = 'sun';
sun.position.set(6, 12, 8);
sun.target.position.set(0, 0, 0);
sun.castShadow = true;
scene.add(sun);

// --- arena ---------------------------------------------------------------
const bounds = { minX: -9, maxX: 9, minZ: -6, maxZ: 6 };

const floor = new Mesh(
  'plane',
  new MeshStandardMaterial({ color: 0x2a3550, roughness: 0.92, metalness: 0.05 }),
);
floor.name = 'floor';
floor.scale.set(20, 1, 14);
floor.receiveShadow = true;
scene.add(floor);

const wallMaterial = new MeshStandardMaterial({ color: 0x1c2740, roughness: 0.7, metalness: 0.15 });
const walls = [
  { name: 'wall_n', x: 0, z: -6.5, sx: 20, sz: 0.6 },
  { name: 'wall_s', x: 0, z: 6.5, sx: 20, sz: 0.6 },
  { name: 'wall_w', x: -9.5, z: 0, sx: 0.6, sz: 14 },
  { name: 'wall_e', x: 9.5, z: 0, sx: 0.6, sz: 14 },
];
for (const spec of walls) {
  const wall = new Mesh('box', wallMaterial);
  wall.name = spec.name;
  wall.position.set(spec.x, 0.75, spec.z);
  wall.scale.set(spec.sx, 1.5, spec.sz);
  wall.castShadow = true;
  wall.receiveShadow = true;
  scene.add(wall);
}

// Colliders the kinematic character slides around.
const obstacles = [
  { kind: 'circle', x: -4, z: -2, radius: 1.1 },
  { kind: 'circle', x: 4, z: 2, radius: 1.1 },
  { kind: 'box', minX: -1, maxX: 1, minZ: -0.8, maxZ: 0.8 },
];
const pillarMaterial = new MeshStandardMaterial({ color: 0x3c4c72, roughness: 0.55, metalness: 0.3 });
obstacles.forEach((obstacle, index) => {
  const mesh = new Mesh(obstacle.kind === 'circle' ? 'cylinder' : 'box', pillarMaterial);
  mesh.name = 'pillar_' + index;
  if (obstacle.kind === 'circle') {
    mesh.position.set(obstacle.x, 1.2, obstacle.z);
    mesh.scale.set(obstacle.radius * 2, 2.4, obstacle.radius * 2);
  } else {
    mesh.position.set(
      (obstacle.minX + obstacle.maxX) / 2,
      1.0,
      (obstacle.minZ + obstacle.maxZ) / 2,
    );
    mesh.scale.set(obstacle.maxX - obstacle.minX, 2, obstacle.maxZ - obstacle.minZ);
  }
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  scene.add(mesh);
});

// --- player + collectibles ----------------------------------------------
const character = new KinematicCharacter({
  x: 0,
  y: 0,
  z: 4.5,
  radius: 0.55,
  maxSpeed: 6.5,
  acceleration: 45,
  damping: 14,
  bounds,
  obstacles,
});

const player = new Mesh(
  'capsule',
  new MeshStandardMaterial({ color: 0x5d8dff, roughness: 0.35, metalness: 0.25 }),
);
player.name = 'player';
player.scale.set(1.1, 2.0, 1.1);
player.castShadow = true;
scene.add(player);

const orbSpots = [
  { x: -6.5, z: -3.5, color: 0xffc857 },
  { x: -2.5, z: 3.2, color: 0x59e0b4 },
  { x: 6.5, z: -3.2, color: 0xffc857 },
  { x: 2.2, z: -4.2, color: 0x59e0b4 },
  { x: 7.2, z: 3.8, color: 0xffc857 },
  { x: -7.2, z: 3.6, color: 0x59e0b4 },
];
const orbs = orbSpots.map((spot, index) => {
  const mesh = new Mesh(
    'sphere',
    new MeshStandardMaterial({ color: spot.color, roughness: 0.2, metalness: 0.35 }),
  );
  mesh.name = 'orb_' + index;
  mesh.position.set(spot.x, 0.9, spot.z);
  mesh.scale.set(0.7, 0.7, 0.7);
  mesh.castShadow = true;
  scene.add(mesh);
  return { mesh, x: spot.x, z: spot.z, phase: index * 1.7, collected: false };
});

// --- runtime: input, camera follow, session, loop -----------------------
const input = new ActionInput({
  bindings: { pause: ['KeyP', 'Escape'], restart: ['KeyR'] },
  axes: {
    moveX: { negative: ['KeyA', 'ArrowLeft'], positive: ['KeyD', 'ArrowRight'] },
    moveZ: { negative: ['KeyW', 'ArrowUp'], positive: ['KeyS', 'ArrowDown'] },
  },
});

const follow = new FollowCamera(camera, {
  offset: [0, 8.5, 10],
  lookAtOffset: [0, 0.9, 0],
  damping: 6,
});
follow.snap(character.position);

const store = new SaveStore({ namespace: 'boxengine-game-template' });
const session = new GameSession({ store, bestKey: 'best' });
const hud = document.getElementById('hud');
const hint = document.getElementById('hint');
let remaining = orbs.length;

function syncTransforms() {
  player.position.set(character.position.x, 1.0, character.position.z);
}

function renderHud() {
  const lines = [
    'Score ' + session.score + '    Best ' + session.best,
    'Orbs  ' + remaining + '/' + orbs.length + '    ' + session.status.toUpperCase(),
  ];
  hud.textContent = lines.join('\\n');
}

function resetRun() {
  remaining = orbs.length;
  for (const orb of orbs) {
    orb.collected = false;
    orb.mesh.visible = true;
  }
  character.teleport(0, 0, 4.5);
  follow.snap(character.position);
  syncTransforms();
  session.restart();
  hint.textContent = 'WASD / Arrows move · collect every orb · P pause · R restart';
  renderHud();
}

const loop = new GameLoop({
  update(dt) {
    if (session.status !== 'running') return;
    character.setMoveInput(input.axis('moveX'), input.axis('moveZ'));
    character.update(dt);
    syncTransforms();

    for (const orb of orbs) {
      if (orb.collected) continue;
      if (Math.hypot(character.position.x - orb.x, character.position.z - orb.z) < 1.15) {
        orb.collected = true;
        orb.mesh.visible = false;
        remaining -= 1;
        session.addScore(10);
      }
    }
    if (remaining === 0) {
      session.addScore(50);
      session.finish();
      loop.pause();
      hint.textContent = 'All orbs collected — press R to play again';
    }
  },
  render(alpha, delta) {
    const time = performance.now() / 1000;
    if (input.pressed('pause') && !session.over) {
      if (session.status === 'paused') {
        session.resume();
        loop.resume();
      } else if (session.status === 'running') {
        session.pause();
        loop.pause();
      }
    }
    if (input.pressed('restart')) {
      resetRun();
      loop.resume();
    }
    for (const orb of orbs) {
      if (orb.collected) continue;
      orb.mesh.rotation.y = time * 1.6 + orb.phase;
      orb.mesh.position.y = 0.9 + Math.sin(time * 2.2 + orb.phase) * 0.14;
    }
    follow.update(delta, character.position);
    renderer.render(scene, camera);
    renderHud();
    input.endFrame();
  },
});

window.addEventListener('beforeunload', () => {
  loop.dispose();
  input.dispose();
  follow.dispose();
  character.dispose();
  session.dispose();
  store.dispose();
  renderer.dispose();
});

resetRun();
loop.start();

// Test/observability hook: state stays driven by the real runtime.
window.__game = { renderer, scene, camera, loop, session, character, input, follow, store, orbs, resetRun };
`;
}

function readme(name: string, template: ScaffoldTemplate): string {
  if (template === 'game') {
    return [
      `# ${name}`,
      '',
      'Playable BoxEngine starter generated by `boxengine create --template game`.',
      '',
      'Collect all six orbs with the kinematic character. Score and best score are',
      'persisted through `SaveStore` (namespace `boxengine-game-template`).',
      '',
      '## Run',
      '',
      '```sh',
      'npm install',
      'npm run dev',
      '```',
      '',
      '## Controls',
      '',
      '- `WASD` / arrow keys: move',
      '- `P` / `Escape`: pause and resume',
      '- `R`: restart the run',
      '',
      '## What is wired up',
      '',
      '- `@boxuniverse/boxengine/wasm` + `@boxuniverse/boxengine/compat`: the Rust/WASM',
      '  renderer, three.js-style scene, PBR materials and shadows.',
      '- `@boxuniverse/boxengine/game`: `GameLoop` (fixed step), `ActionInput`,',
      '  `KinematicCharacter`, `FollowCamera`, `GameSession` and `SaveStore`.',
      '- Edit `main.js` to change the arena, orbs or rules; every runtime module has a',
      '  `dispose()` and the page cleans up on `beforeunload`.',
      '',
    ].join('\n');
  }
  return [
    `# ${name}`,
    '',
    '3D showcase generated by `boxengine create --template showcase`.',
    '',
    'Shows the compat (three.js-style) layer on top of the Rust/WASM engine:',
    '',
    '- `MeshStandardMaterial` PBR exhibits (metal, rough, glossy)',
    '- directional shadow casting plus point lights',
    '- ACES filmic tone mapping',
    '- `OrbitControls` with damping',
    '- one `InstancedMesh` ring drawn with GPU instancing',
    '',
    '## Run',
    '',
    '```sh',
    'npm install',
    'npm run dev',
    '```',
    '',
    'Drag to orbit, scroll to zoom. Edit `main.js` to add meshes, lights or',
    'materials; see `js/README.md` in the engine repo for the compat API surface.',
    '',
  ].join('\n');
}

/** Files for `--template game`: a playable collect-the-orbs starter. */
export function gameTemplateFiles(name: string, version: string): ScaffoldFile[] {
  return [
    {
      path: 'package.json',
      content: packageJson(name, version, { dev: 'boxengine serve .' }),
    },
    {
      path: 'index.html',
      content: gameHtml(name),
    },
    {
      path: 'main.js',
      content: gameMain(),
    },
    {
      path: 'README.md',
      content: readme(name, 'game'),
    },
  ];
}

function showcaseHtml(name: string): string {
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${name}</title>
<style>
  :root { color-scheme: dark; }
  html, body { margin: 0; height: 100%; overflow: hidden; background: #05060a; font-family: system-ui, -apple-system, 'Segoe UI', sans-serif; }
  canvas { display: block; width: 100vw; height: 100vh; touch-action: none; }
  #hud { position: fixed; left: 12px; top: 12px; padding: 8px 10px; border-radius: 6px; background: rgba(4, 8, 14, 0.66); color: #9fb4d8; font: 12px/1.55 ui-monospace, 'Cascadia Mono', Consolas, monospace; white-space: pre; pointer-events: none; }
  #title { position: fixed; right: 14px; top: 12px; color: #dbe6f8; font-size: 13px; letter-spacing: 0.08em; text-transform: uppercase; text-align: right; pointer-events: none; }
  #title small { display: block; margin-top: 3px; color: #6f82a3; font-size: 11px; letter-spacing: 0.04em; text-transform: none; }
</style>
</head>
<body>
<canvas id="stage"></canvas>
<div id="hud">initialising…</div>
<div id="title">${name}<small>PBR · shadows · orbit · instancing</small></div>
<script type="module" src="./main.js"></script>
</body>
</html>
`;
}

function showcaseMain(): string {
  return `import init, { BoxEngineWasm } from '@boxuniverse/boxengine/wasm';
import {
  ACESFilmicToneMapping,
  AmbientLight,
  Color,
  DirectionalLight,
  Euler,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshStandardMaterial,
  OrbitControls,
  PerspectiveCamera,
  PointLight,
  Quaternion,
  Scene,
  Vector3,
  WebGLRenderer,
  setEngineFactory,
} from '@boxuniverse/boxengine/compat';

await init();
setEngineFactory((canvas) => {
  const engine = new BoxEngineWasm(canvas.id);
  window.__boxengine = engine;
  return engine;
});

const renderer = new WebGLRenderer({ canvas: '#stage', antialias: true });
renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
renderer.setClearColor(0x05070c);
renderer.shadowMap.enabled = true;
renderer.toneMapping = ACESFilmicToneMapping;
renderer.toneMappingExposure = 1.15;

const scene = new Scene();
scene.background = new Color(0x080b12);

const camera = new PerspectiveCamera(42, 1, 0.1, 200);
camera.position.set(7.5, 5.2, 10.5);

const controls = new OrbitControls(camera, renderer.domElement);
controls.target.set(0, 1.6, 0);
controls.enableDamping = true;
controls.dampingFactor = 0.075;
controls.minDistance = 5;
controls.maxDistance = 24;
controls.maxPolarAngle = Math.PI * 0.48;

function resize() {
  const width = window.innerWidth;
  const height = window.innerHeight;
  renderer.setSize(width, height);
  camera.aspect = width / height;
  camera.updateProjectionMatrix();
}
window.addEventListener('resize', resize);
resize();

// --- stage ---------------------------------------------------------------
const floor = new Mesh(
  'plane',
  new MeshStandardMaterial({ color: 0x2c3240, roughness: 0.78, metalness: 0.08 }),
);
floor.name = 'floor';
floor.scale.set(26, 1, 18);
floor.receiveShadow = true;
scene.add(floor);

const backWall = new Mesh(
  'box',
  new MeshStandardMaterial({ color: 0x232a38, roughness: 0.85, metalness: 0.02 }),
);
backWall.name = 'wall_back';
backWall.position.set(0, 4, -8.5);
backWall.scale.set(26, 8, 0.3);
backWall.receiveShadow = true;
scene.add(backWall);

// Instanced ring of pillars: one InstancedMesh group, one instanced draw call.
const ringCount = 12;
const ring = new InstancedMesh(
  'box',
  new MeshStandardMaterial({ color: 0xffffff, roughness: 0.3, metalness: 0.5 }),
  ringCount,
);
ring.name = 'ring';
const palette = [0xffc35a, 0x4d7bd8, 0x4fc48a, 0xd9704a];
for (let i = 0; i < ringCount; i += 1) {
  const angle = (i / ringCount) * Math.PI * 2;
  ring.setMatrixAt(
    i,
    new Matrix4().compose(
      new Vector3(Math.cos(angle) * 6.0, 0.7, Math.sin(angle) * 6.0),
      new Quaternion().setFromEuler(new Euler(0, -angle, 0)),
      new Vector3(0.42, 1.4, 0.42),
    ),
  );
  ring.setColorAt(i, palette[i % palette.length]);
}
ring.castShadow = true;
scene.add(ring);

// --- PBR exhibits ---------------------------------------------------------
const pedestalMaterial = new MeshStandardMaterial({ color: 0x767d89, roughness: 0.85, metalness: 0.0 });
const exhibits = [
  { name: 'gold', geometry: 'sphere', color: 0xffc35a, roughness: 0.12, metalness: 1.0, scale: 1.7, y: 2.6 },
  { name: 'copper', geometry: 'torus', color: 0xd9704a, roughness: 0.28, metalness: 0.9, scale: 1.8, y: 2.55 },
  { name: 'pearl', geometry: 'sphere', color: 0xf0ecdf, roughness: 0.38, metalness: 0.0, scale: 1.6, y: 2.55 },
  { name: 'cobalt', geometry: 'box', color: 0x4d7bd8, roughness: 0.2, metalness: 0.35, scale: 1.45, y: 2.55 },
  { name: 'jade', geometry: 'cone', color: 0x4fc48a, roughness: 0.55, metalness: 0.0, scale: 1.7, y: 2.7 },
];
const exhibitMeshes = exhibits.map((spec, index) => {
  const x = (index - (exhibits.length - 1) / 2) * 2.7;
  const pedestal = new Mesh('cylinder', pedestalMaterial);
  pedestal.name = 'pedestal_' + spec.name;
  pedestal.position.set(x, 0.65, -2.8);
  pedestal.scale.set(1.0, 1.3, 1.0);
  pedestal.castShadow = true;
  pedestal.receiveShadow = true;
  scene.add(pedestal);

  const mesh = new Mesh(
    spec.geometry,
    new MeshStandardMaterial({
      color: spec.color,
      roughness: spec.roughness,
      metalness: spec.metalness,
    }),
  );
  mesh.name = 'exhibit_' + spec.name;
  mesh.position.set(x, spec.y, -2.8);
  mesh.scale.set(spec.scale, spec.scale, spec.scale);
  mesh.castShadow = true;
  scene.add(mesh);
  return { mesh, baseY: spec.y, phase: index * 0.9 };
});

// --- lights ----------------------------------------------------------------
scene.add(new AmbientLight(0x8ba0c8, 0.25));

const key = new DirectionalLight(0xfff0d8, 2.4);
key.name = 'key';
key.position.set(6, 11, 7);
key.target.position.set(0, 1, -1);
key.castShadow = true;
scene.add(key);

const warm = new PointLight(0xff7a3c, 14, 16);
warm.name = 'warm_point';
warm.position.set(-5.5, 3.0, 3.2);
scene.add(warm);

const cool = new PointLight(0x4a86ff, 12, 16);
cool.name = 'cool_point';
cool.position.set(5.5, 2.6, 2.6);
scene.add(cool);

// --- loop --------------------------------------------------------------------
renderer.setAnimationLoop((time) => {
  const t = time / 1000;
  ring.rotation.y = t * 0.12;
  for (const exhibit of exhibitMeshes) {
    exhibit.mesh.position.y = exhibit.baseY + Math.sin(t * 1.2 + exhibit.phase) * 0.1;
    exhibit.mesh.rotation.y = t * 0.45 + exhibit.phase;
  }
  warm.position.x = -5.5 + Math.sin(t * 0.5) * 1.4;
  cool.position.x = 5.5 + Math.cos(t * 0.5) * 1.4;

  controls.update();
  renderer.render(scene, camera);
});

window.addEventListener('beforeunload', () => {
  controls.dispose();
  renderer.dispose();
});

window.__compat = { renderer, scene, camera, controls, ring };
`;
}

/** Files for `--template showcase`: a PBR + shadows + orbit + instancing 3D page. */
export function showcaseTemplateFiles(name: string, version: string): ScaffoldFile[] {
  return [
    {
      path: 'package.json',
      content: packageJson(name, version, { dev: 'boxengine serve .' }),
    },
    {
      path: 'index.html',
      content: showcaseHtml(name),
    },
    {
      path: 'main.js',
      content: showcaseMain(),
    },
    {
      path: 'README.md',
      content: readme(name, 'showcase'),
    },
  ];
}
