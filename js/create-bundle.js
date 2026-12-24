const fs = require('fs');
const path = require('path');

const distDir = path.join(__dirname, 'dist');
const outputFile = path.join(distDir, 'boxengine-bundle.js');

// Files in dependency order - each builds on previous
const order = [
  'math/Vec3.js',
  'math/Mat4.js',
  'math/Color.js',
  'types.js',
  'Geometry.js',
  'Material.js',
  'StandardMaterial.js',
  'Light.js',
  'Camera.js',
  'Mesh.js',
  'Renderer.js',
  'Shader.js',
  'shaders/index.js',
  'Texture.js',
  'TextureLoader.js',
  'WebGLRenderer.js',
  'InputManager.js',
  'SceneNode.js',
  'Scene.js',
  'AudioManager.js',
  'controls/OrbitControls.js',
  'controls/PointerLockControls.js',
  'controls/FlyControls.js',
  'postprocessing/EffectComposer.js',
  'postprocessing/BloomPass.js',
  'postprocessing/FXAAPass.js',
  'postprocessing/VignettePass.js',
  'postprocessing/OutlinePass.js',
  'Raycaster.js',
  'Animation.js',
  'InstancedMesh.js',
  'EventSystem.js',
  'ParticleSystem.js',
  'FrustumCulling.js',
  'ObjectPool.js',
  'ShaderCache.js',
  'GeometryMerger.js',
  'LOD.js',
  'BoxEngine.js',
];

// Classes we want to export to BoxEngine namespace
const exportClasses = [
  'Vec3', 'Mat4', 'Color',
  'Geometry', 'Material', 'StandardMaterial', 'MaterialPresets',
  'Light', 'Camera', 'Mesh', 'Renderer', 'WebGLRenderer',
  'Shader', 'ShaderSources',
  'Texture', 'TextureLoader',
  'InputManager',
  'SceneNode', 'Scene',
  'AudioManager', 'AudioSource',
  'OrbitControls', 'PointerLockControls', 'FlyControls',
  'EffectComposer', 'BloomPass', 'FXAAPass', 'VignettePass', 'OutlinePass',
  'Raycaster', 'TweenManager', 'TweenController', 'Easing', 'AnimationClip', 'AnimationMixer',
  'InstancedMesh', 'InstancedPresets',
  'EventSystem', 'EventMixin',
  'ParticleSystem', 'ParticleEmitter', 'ParticlePresets',
  'Frustum', 'CullingSystem',
  'ObjectPool', 'Vec3Pool', 'Mat4Pool', 'AutoPool', 'MeshPool',
  'ShaderCache', 'MaterialCache',
  'GeometryMerger', 'StaticGeometry',
  'LODObject', 'LODManager', 'LODPresets',
];

let bundle = `/**
 * BoxEngine WebGL2 - Bundled for browser use
 * Auto-generated bundle from TypeScript compilation
 */
var BoxEngine = {};

`;

for (const file of order) {
  const filePath = path.join(distDir, file);
  if (!fs.existsSync(filePath)) {
    console.warn('Missing:', file);
    continue;
  }
  let content = fs.readFileSync(filePath, 'utf8');

  // Remove source map comments
  content = content.replace(/\/\/# sourceMappingURL=.*\.map/g, '');

  // Remove ES module syntax
  content = content.replace(/import\s+.*from\s+['"].*['"];\s*/g, '');
  content = content.replace(/export\s*\{[^}]*\}\s*from\s+['"].*['"];\s*/g, '');
  content = content.replace(/export\s*\{\s*\};?\s*/g, '');
  content = content.replace(/export\s+class\s+/g, 'class ');
  content = content.replace(/export\s+function\s+/g, 'function ');
  content = content.replace(/export\s+const\s+/g, 'const ');
  content = content.replace(/export\s+let\s+/g, 'let ');
  content = content.replace(/export\s+var\s+/g, 'var ');
  content = content.replace(/export\s+default\s+/g, '');

  // Rename BoxEngine class to BoxEngineCore to avoid namespace collision
  if (file === 'BoxEngine.js') {
    content = content.replace(/class BoxEngine\s/g, 'class BoxEngineCore ');
    content = content.replace(/new BoxEngine\(/g, 'new BoxEngineCore(');
    content = content.replace(/BoxEngine\./g, 'BoxEngineCore.');
  }

  bundle += `/** ${file} **/\n`;
  bundle += content + '\n\n';
}

// Legacy convenience aliases used by historical examples (setMetalness -> setMetallic).
bundle += `/** Compatibility aliases **/
if (typeof Material !== 'undefined') {
  Material.prototype.setMetalness = Material.prototype.setMetallic;
  Material.prototype.getMetalness = Material.prototype.getMetallic;
}
`;

// Assign all known classes to BoxEngine namespace
bundle += `/** Exports **/
`;
for (const cls of exportClasses) {
  bundle += `if (typeof ${cls} !== 'undefined') BoxEngine.${cls} = ${cls};\n`;
}
bundle += `if (typeof BoxEngineCore !== 'undefined') BoxEngine.BoxEngine = BoxEngineCore;\n`;
bundle += `\nif (typeof window !== 'undefined') {
  window.BoxEngine = BoxEngine;
}
`;

// Legacy global-class compatibility bundle: examples/wasm/ basic.html et al.
// expect `new BoxEngine(...)` and bare class names, while boxengine-bundle.js
// exposes a `BoxEngine` namespace. Bridge both styles on top of the compiled
// TypeScript/WebGL2 engine (never a Canvas2D mock).
const legacyShim = `
/** Legacy global-class compatibility shim over the real TS/WebGL2 bundle **/
(function () {
  if (typeof window === 'undefined') return;
  var ns = window.BoxEngine;
  if (!ns || typeof ns.BoxEngine !== 'function') return;
  var Core = ns.BoxEngine;
  for (var key in ns) {
    if (key !== 'BoxEngine' && typeof window[key] === 'undefined') window[key] = ns[key];
  }
  function toColor(r, g, b, a) {
    if (r instanceof Color) return r;
    if (typeof r === 'number') return new Color(r, g === undefined ? r : g, b === undefined ? r : b, a === undefined ? 1 : a);
    return new Color(1, 1, 1, 1);
  }
  var materialSetColor = Material.prototype.setColor;
  Material.prototype.setColor = function (r, g, b, a) {
    return materialSetColor.call(this, r instanceof Color ? r : toColor(r, g, b, a));
  };
  var materialSetEmissive = Material.prototype.setEmissive;
  Material.prototype.setEmissive = function (r, g, b) {
    return materialSetEmissive.call(this, r instanceof Color ? r : toColor(r, g === undefined ? r : g, b === undefined ? r : b, 1));
  };
  var lightSetColor = Light.prototype.setColor;
  Light.prototype.setColor = function (r, g, b, a) {
    return lightSetColor.call(this, r instanceof Color ? r : toColor(r, g, b, a));
  };
  var sceneCreateMesh = Scene.prototype.createMesh;
  Scene.prototype.createMesh = function (name) {
    var mesh = sceneCreateMesh.call(this, name);
    if (!mesh.getMaterial()) mesh.setMaterial(new Material('mat_' + name));
    return mesh;
  };
  Mesh.prototype.setColor = function (r, g, b, a) {
    var mat = this.getMaterial();
    if (!mat) { mat = new Material('mat_' + this.getName()); this.setMaterial(mat); }
    mat.setColor(r, g, b, a);
    return this;
  };
  Mesh.prototype.getColor = function () {
    var mat = this.getMaterial();
    var c = mat && mat.getColor ? mat.getColor() : new Color(1, 1, 1, 1);
    return [c.r, c.g, c.b, c.a === undefined ? 1 : c.a];
  };
  Material.prototype.setMetalness = Material.prototype.setMetallic;
  Material.prototype.getMetalness = Material.prototype.getMetallic;
  Scene.prototype.object_count = function () { return this.meshes.size; };
  Scene.prototype.object_names = function () { return Array.from(this.meshes.keys()); };
  Scene.prototype.clearScene = function () {
    this.meshes.clear();
    this.lights.clear();
    this.activeCamera = this.cameras.values().next().value || null;
    return this;
  };
  Core.prototype.exportSceneToJson = function () {
    var scene = this.getActiveScene();
    if (!scene) return JSON.stringify({ version: 1, meshes: [], lights: [] });
    var meshes = [];
    scene.meshes.forEach(function (m) {
      var p = m.getPosition(), r = m.getRotation(), s = m.getScale();
      var mat = m.getMaterial();
      var c = mat && mat.getColor ? mat.getColor() : new Color(1, 1, 1, 1);
      meshes.push({
        name: m.getName(),
        position: [p.x, p.y, p.z], rotation: [r.x, r.y, r.z], scale: [s.x, s.y, s.z],
        color: [c.r, c.g, c.b, c.a === undefined ? 1 : c.a],
        roughness: mat ? mat.getRoughness() : 0.5,
        metallic: mat ? mat.getMetallic() : 0.0,
        opacity: mat ? mat.getOpacity() : 1.0,
        visible: m.visible !== false,
      });
    });
    var lights = [];
    scene.lights.forEach(function (l) {
      var c = l.getColor(), p = l.getPosition(), d = l.getDirection();
      lights.push({
        name: l.getName(), type: l.getType(),
        color: [c.r, c.g, c.b, c.a === undefined ? 1 : c.a],
        intensity: l.getIntensity(),
        position: [p.x, p.y, p.z], direction: [d.x, d.y, d.z],
      });
    });
    return JSON.stringify({ version: 1, meshes: meshes, lights: lights });
  };
  Core.prototype.loadSceneFromJson = function (json) {
    var data = typeof json === 'string' ? JSON.parse(json) : json;
    var scene = this.getActiveScene();
    if (!scene) throw new Error('No active scene');
    scene.clearScene();
    (data.meshes || []).forEach(function (item) {
      var m = scene.createMesh(item.name);
      if (item.position) m.setPosition(item.position[0], item.position[1], item.position[2]);
      if (item.rotation) m.setRotation(item.rotation[0], item.rotation[1], item.rotation[2]);
      if (item.scale) m.setScale(item.scale[0], item.scale[1], item.scale[2]);
      if (item.color) m.setColor(item.color[0], item.color[1], item.color[2], item.color[3] === undefined ? 1 : item.color[3]);
      if (item.opacity !== undefined) m.getMaterial().setOpacity(item.opacity);
      if (item.roughness !== undefined) m.getMaterial().setRoughness(item.roughness);
      if (item.metallic !== undefined) m.getMaterial().setMetallic(item.metallic);
      m.visible = item.visible !== false;
    });
    (data.lights || []).forEach(function (item) {
      var l = scene.createLight(item.name, item.type);
      if (item.color) l.setColor(item.color[0], item.color[1], item.color[2], 1);
      if (item.intensity !== undefined) l.setIntensity(item.intensity);
      if (item.position) l.setPosition(item.position[0], item.position[1], item.position[2]);
      if (item.direction) l.setDirection(item.direction[0], item.direction[1], item.direction[2]);
    });
    return scene;
  };
  Object.assign(Core, ns);
  window.BoxEngine = Core;
})();
`;

// Small deterministic math helper used by historical procedural-texture pages.
const utilsBundle = `/**
 * BoxEngine legacy math utilities (pure JS, no GL calls).
 */
(function (root) {
  function hash2(x, y) {
    var n = Math.sin(x * 127.1 + y * 311.7) * 43758.5453123;
    return n - Math.floor(n);
  }
  function noise(x, y) {
    var ix = Math.floor(x), iy = Math.floor(y);
    var fx = x - ix, fy = y - iy;
    var ux = fx * fx * (3 - 2 * fx), uy = fy * fy * (3 - 2 * fy);
    var a = hash2(ix, iy), b = hash2(ix + 1, iy);
    var c = hash2(ix, iy + 1), d = hash2(ix + 1, iy + 1);
    return (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy;
  }
  function fbm(x, y, octaves) {
    var value = 0, amp = 0.5, freq = 1, norm = 0;
    var n = Math.max(1, Math.min(8, octaves || 4));
    for (var i = 0; i < n; i++) {
      value += noise(x * freq, y * freq) * amp;
      norm += amp;
      amp *= 0.5;
      freq *= 2;
    }
    return value / norm;
  }
  root.BoxEngineUtils = { Math: { hash2: hash2, noise: noise, fbm: fbm } };
})(typeof window !== 'undefined' ? window : globalThis);
`;

fs.mkdirSync(distDir, { recursive: true });
fs.writeFileSync(outputFile, bundle);
fs.writeFileSync(path.join(distDir, 'boxengine-browser.js'), bundle + legacyShim);
fs.writeFileSync(path.join(distDir, 'boxengine-utils.js'), utilsBundle);
// `tsc` keeps extensionless imports for bundlers; Node needs to know the
// directory is ESM so `dist/cli/index.js` and friends load without a warning.
fs.writeFileSync(path.join(distDir, 'package.json'), '{\n  "type": "module"\n}\n');
console.log('Bundle created:', outputFile);
console.log('Bundle size:', fs.statSync(outputFile).size, 'bytes');
console.log('Legacy shims: boxengine-browser.js, boxengine-utils.js');
