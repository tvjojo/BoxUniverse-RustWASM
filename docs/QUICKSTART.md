# BoxEngine Quick Start Guide


<!-- truth-banner:v1 -->
> ⚠️ **历史文档（2026-12 之前），内容未经验证**
>
> 本文件记录的是当时的设计意图与宣称能力。2026-12-01 的审计确认其中多项能力
> **尚未实现或从未接入渲染路径**（例如 WebGPU 后端、glTF、阴影）。请勿以本文档
> 作为实现状态的依据。
>
> - 当前真实能力：[README「已验证可用」](../README.md) ＋ [capability-matrix.json](../capability-matrix.json)
> - 完整差距：[与 three.js r187 的差距分析](../docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)
> - 执行计划：[2027 产品与工程升级计划 v2.2](../docs/plan/2027-ENGINE-PRODUCT-PLAN.md)
> - 已确认决策：[ENGINE-UPGRADE-2027.md](../ENGINE-UPGRADE-2027.md)

---


Get started with BoxEngine in 5 minutes!

## Installation

### npm

```bash
npm install @boxuniverse/boxengine
```

### CDN

```html
<script type="module">
    import { BoxEngine } from 'https://unpkg.com/@boxuniverse/boxengine/dist/index.esm.js';
</script>
```

### PHP (Composer)

```bash
composer require boxuniverse/boxengine
```

## Basic Usage

### HTML

```html
<!DOCTYPE html>
<html>
<head>
    <script type="module">
        import { BoxEngine } from './boxengine_wasm.js';
        
        const engine = new BoxEngine('canvas');
        await engine.initialize();
        
        const scene = engine.createScene();
        const camera = scene.createCamera('main');
        camera.setPosition(5, 5, 5);
        camera.setTarget(0, 0, 0);
        
        const cube = scene.createMesh('cube');
        cube.setPosition(0, 1, 0);
        
        function animate() {
            cube.setRotation(0, cube.getRotation().y + 1, 0);
            engine.render();
            requestAnimationFrame(animate);
        }
        animate();
    </script>
</head>
<body>
    <canvas id="canvas" width="800" height="600"></canvas>
</body>
</html>
```

### PHP

```php
<?php
use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

$engine = new Engine('canvas3d');

$scene = $engine->scene()
    ->addDirectionalLight('sun', [0.5, 1, 0.3])
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0])
    ->setCamera([10, 8, 10], [0, 0, 0]);

echo $engine->renderPage($scene);
?>
```

## Core Concepts

### Scene

A scene is a container for all 3D objects, lights, and cameras.

```javascript
const scene = engine.createScene('my-scene');
```

### Mesh

A mesh is a 3D object with geometry and material.

```javascript
const cube = scene.createMesh('cube');
cube.setPosition(0, 1, 0);
cube.setScale(2, 2, 2);
```

### Camera

The camera defines the view of the scene.

```javascript
const camera = scene.createCamera('main');
camera.setPosition(5, 5, 5);
camera.setTarget(0, 0, 0);
camera.setPerspective(45, 0.1, 1000);
```

### Light

Lights illuminate the scene.

```javascript
// Directional light (like sun)
const sun = scene.createLight('sun', 'directional');
sun.setDirection(0.5, 1, 0.3);
sun.setIntensity(1.5);

// Point light (like a lamp)
const lamp = scene.createLight('lamp', 'point');
lamp.setPosition(0, 5, 0);
lamp.setRange(10);
```

### Material

Materials define how objects look.

```javascript
const material = Material.standard();
material.setColor(new Color(1, 0, 0, 1));
material.setRoughness(0.5);
material.setMetallic(0.8);
```

### Geometry

Geometric shapes for creating meshes.

```javascript
const cube = Geometry.box(1, 1, 1);
const sphere = Geometry.sphere(1, 32, 16);
const plane = Geometry.plane(10, 10);
```

## Physics

### Creating Physics World

```javascript
import { PhysicsWorld, RigidBody, Collider } from '@boxuniverse/boxengine';

const world = new PhysicsWorld();
world.setGravity(0, -9.81, 0);
```

### Adding Physics Objects

```javascript
// Create a dynamic body
const body = RigidBody.dynamic();
body.setMass(1.0);
body.setPosition(0, 10, 0);

// Create a collider
const collider = Collider.sphere(1.0);

// Add to world
const bodyId = world.addBody(body, collider);
```

### Updating Physics

```javascript
function animate() {
    world.step(1 / 60);
    
    // Update visual positions from physics
    const body = world.getBody(bodyId);
    mesh.setPosition(body.position.x, body.position.y, body.position.z);
    
    engine.render();
    requestAnimationFrame(animate);
}
```

## Animation

### Creating Animations

```javascript
import { Animation, AnimationClip, Keyframe } from '@boxuniverse/boxengine';

// Create a clip
const clip = new AnimationClip('rotate');
clip.addKeyframe(new Keyframe(0, { x: 0, y: 0, z: 0 }));
clip.addKeyframe(new Keyframe(1, { x: 0, y: 360, z: 0 }));

// Create animation
const animation = new Animation(clip);
animation.setLooped(true);
animation.play();
```

### Updating Animation

```javascript
function animate() {
    animation.update(1 / 60);
    
    const rotation = animation.currentValue();
    mesh.setRotation(rotation.x, rotation.y, rotation.z);
    
    engine.render();
    requestAnimationFrame(animate);
}
```

## Particles

### Creating Particle System

```javascript
import { ParticleSystem, ParticleEmitter, ParticleConfig } from '@boxuniverse/boxengine';

const system = new ParticleSystem();
system.setGravity(0, -9.81, 0);

const config = new ParticleConfig({
    emissionRate: 10,
    lifetime: 2.0,
    startSpeed: 5.0,
    startSize: 0.1,
    endSize: 0.01,
    shape: 'cone',
});

const emitter = new ParticleEmitter(config);
emitter.setPosition(0, 0, 0);
system.addEmitter(emitter);
```

### Updating Particles

```javascript
function animate() {
    system.update(1 / 60);
    
    // Render particles
    const particles = system.particles();
    // ... render each particle
    
    engine.render();
    requestAnimationFrame(animate);
}
```

## Loading BoxUniverse Scenes

```javascript
// Load .boxgame file
const scene = await engine.loader.loadBoxGame('scene.boxgame');

// Load .boxscene file
const scene = await engine.loader.loadBoxScene('scene.boxscene');

// Load from JSON
const scene = engine.loader.loadFromJson(jsonString);
```

## Tips

1. **Use WebGPU when available** for best performance
2. **Enable instancing** for many similar objects
3. **Use LOD** for complex scenes
4. **Optimize WASM** with `wasm-opt -Oz`
5. **Enable compression** on your web server

## Next Steps

- Read the [API Reference](API.md)
- Check out the [Examples](../examples/)
- Join our [Community](https://discord.gg/boxuniverse)
