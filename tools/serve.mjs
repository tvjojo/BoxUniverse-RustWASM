import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const port = Number(process.env.PORT || 4173);

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.map': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.svg': 'image/svg+xml',
  '.glb': 'model/gltf-binary',
  '.gltf': 'model/gltf+json',
  '.hdr': 'image/vnd.radiance',
  '.rgbe': 'image/vnd.radiance',
  '.pic': 'image/vnd.radiance',
  '.exr': 'image/x-exr',
};

const server = http.createServer((req, res) => {
  const url = new URL(req.url, `http://localhost:${port}`);
  let rel = decodeURIComponent(url.pathname);

  // Historical example pages have no favicon; avoid a 404 console error.
  if (rel === '/favicon.ico') {
    res.writeHead(204).end();
    return;
  }

  // Root index: also serves as Playwright's readiness probe.
  if (rel === '/' || rel === '') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
    res.end(`<!DOCTYPE html><meta charset="utf-8"><title>BoxEngine static server</title>
<p>Serving <code>${root}</code> on port ${port}.</p>
<ul>
<li><a href="/examples/rust/triangle.html">rust/triangle</a></li>
<li><a href="/examples/rust/lit-cube.html">rust/lit-cube</a></li>
<li><a href="/examples/rust/textured-cube.html">rust/textured-cube</a></li>
<li><a href="/examples/rust/physics-stack.html">rust/physics-stack (100 boxes, real physics)</a></li>
<li><a href="/examples/rust/physics-character.html">rust/physics-character (capsule character: stairs / ramp / jump)</a></li>
<li><a href="/examples/rust/physics-joints.html">rust/physics-joints (distance + slider joints, triggers, raycast)</a></li>
<li><a href="/examples/rust/boxscene.html">rust/boxscene (.boxscene v1 via Node SDK)</a></li>
<li><a href="/examples/php/boxscene.html">php/boxscene (.boxscene v1 via PHP SDK)</a></li>
<li><a href="/examples/rust/scene-grid.html">rust/scene-grid (1024 objects, frustum culling)</a></li>
<li><a href="/examples/rust/hierarchy.html">rust/hierarchy (nested transforms, scene graph)</a></li>
<li><a href="/examples/rust/primitives.html">rust/primitives (box/sphere/plane/cylinder/cone/torus/capsule)</a></li>
<li><a href="/examples/rust/lights.html">rust/lights (directional/point/spot/hemisphere)</a></li>
<li><a href="/examples/rust/materials.html">rust/materials (basic/lambert/phong/standard PBR)</a></li>
<li><a href="/examples/rust/shadows.html">rust/shadows (directional shadow map + PCF)</a></li>
<li><a href="/examples/rust/post.html">rust/post (MSAA/RenderTarget + tone mapping + sRGB)</a></li>
<li><a href="/examples/rust/gltf-animation.html">rust/gltf-animation (glTF node animation)</a></li>
<li><a href="/examples/rust/rigged-bar.html">rust/rigged-bar (CPU skinning)</a></li>
<li><a href="/examples/rust/animation-properties.html">rust/animation-properties (runtime property tracks)</a></li>
<li><a href="/examples/rust/animation-blend.html">rust/animation-blend (weighted actions + crossfade + events)</a></li>
<li><a href="/examples/rust/animation-crowd.html">rust/animation-crowd (100 CPU-skinned characters)</a></li>
<li><a href="/examples/rust/morph-targets.html">rust/morph-targets (CPU morph targets)</a></li>
<li><a href="/examples/rust/draco-model.html">rust/draco-model (Draco-compressed glTF)</a></li>
<li><a href="/examples/rust/ktx2-texture.html">rust/ktx2-texture (KTX2/Basis texture)</a></li>
<li><a href="/examples/rust/meshopt-model.html">rust/meshopt-model (meshopt geometry)</a></li>
<li><a href="/examples/rust/loading-manager.html">rust/loading-manager (progress / cancel / cache)</a></li>
<li><a href="/examples/rust/worker-decode.html">rust/worker-decode (Worker glTF decode)</a></li>
<li><a href="/examples/rust/ibl.html">rust/ibl (HDR environment: prefiltered cubemaps + sky)</a></li>
<li><a href="/examples/rust/hdr-env.html">rust/hdr-env (Radiance .hdr / OpenEXR .exr → IBL)</a></li>
<li><a href="/examples/webgpu/triangle.html">webgpu/triangle (P4-2 Rust/wgpu preview)</a></li>
<li><a href="/examples/webgpu/pbr.html">webgpu/pbr (P4-3 wgpu PBR scene)</a></li>
<li><a href="/examples/webgpu/shadow.html">webgpu/shadow (P4-4 textured shadow scene)</a></li>
<li><a href="/examples/webgpu/bloom.html">webgpu/bloom (P4-5 HDR bloom chain)</a></li>
<li><a href="/examples/webgpu/particles.html">webgpu/particles (P4-6 100k compute particles)</a></li>
<li><a href="/dist-demos/">dist-demos (badge-injected)</a></li>
</ul>`);
    return;
  }

  if (rel.endsWith('/')) rel += 'index.html';

  const filePath = path.normalize(path.join(root, rel));
  if (!filePath.startsWith(root)) {
    res.writeHead(403).end('forbidden');
    return;
  }

  fs.readFile(filePath, (err, data) => {
    if (err) {
      res.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' }).end(`404 ${rel}`);
      return;
    }
    res.writeHead(200, {
      'content-type': MIME[path.extname(filePath).toLowerCase()] || 'application/octet-stream',
      'cache-control': 'no-store',
    });
    res.end(data);
  });
});

server.listen(port, () => {
  console.log(`serving ${root} on http://localhost:${port}`);
});
