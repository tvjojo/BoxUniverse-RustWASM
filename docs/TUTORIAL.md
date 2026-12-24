# BoxEngine Tutorial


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


Complete tutorial for building 3D applications with BoxEngine.

## Table of Contents

1. [Getting Started](#getting-started)
2. [Creating a Scene](#creating-a-scene)
3. [Adding Objects](#adding-objects)
4. [Materials and Colors](#materials-and-colors)
5. [Lighting](#lighting)
6. [Camera Controls](#camera-controls)
7. [Physics](#physics)
8. [Animation](#animation)
9. [Particles](#particles)
10. [Loading BoxUniverse Scenes](#loading-boxuniverse-scenes)
11. [PHP Integration](#php-integration)
12. [Performance Tips](#performance-tips)

---

## Getting Started

### Installation

```bash
npm install @boxuniverse/boxengine
```

### Basic Setup

```html
<!DOCTYPE html>
<html>
<head>
    <script type="module">
        import { BoxEngine } from './boxengine_wasm.js';
        
        // Create engine
        const engine = new BoxEngine('canvas');
        await engine.initialize();
        
        // Create scene
        const scene = engine.createScene();
        
        // Render loop
        function animate() {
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

---

## Creating a Scene

A scene is a container for all 3D objects, lights, and cameras.

```javascript
// Create a named scene
const scene = engine.createScene('my-scene');

// Get scene by name
const scene = engine.getScene('my-scene');

// Set active scene
engine.setActiveScene('my-scene');
```

---

## Adding Objects

### Creating Meshes

```javascript
// Create a cube
const cube = scene.createMesh('cube');
cube.setPosition(0, 1, 0);
cube.setScale(2, 2, 2);

// Create a sphere
const sphere = scene.createMesh('sphere');
sphere.setPosition(3, 0.5, 0);

// Create a plane
const ground = scene.createMesh('ground');
ground.setPosition(0, -0.5, 0);
ground.setScale(20, 0.1, 20);
```

### Setting Properties

```javascript
// Position
cube.setPosition(x, y, z);

// Rotation (in degrees)
cube.setRotation(45, 0, 0);

// Scale
cube.setScale(2, 2, 2);

// Visibility
cube.setVisible(false);
```

### Getting Properties

```javascript
const position = cube.getPosition();
console.log(position.x, position.y, position.z);

const rotation = cube.getRotation();
const scale = cube.getScale();
```

---

## Materials and Colors

### Creating Materials

```javascript
import { Material, Color } from '@boxuniverse/boxengine';

// Standard PBR material
const material = Material.standard();
material.setColor(new Color(1, 0, 0, 1)); // Red
material.setRoughness(0.5);
material.setMetallic(0.8);

// Basic material (no lighting)
const basicMaterial = Material.basic(new Color(0, 1, 0, 1)); // Green
```

### Applying Materials

```javascript
cube.setMaterial(material);
```

---

## Lighting

### Directional Light (Sun)

```javascript
const sun = scene.createLight('sun', 'directional');
sun.setDirection(0.5, 1, 0.3);
sun.setColor(1, 0.95, 0.8);
sun.setIntensity(1.5);
```

### Point Light (Lamp)

```javascript
const lamp = scene.createLight('lamp', 'point');
lamp.setPosition(0, 5, 0);
lamp.setColor(1, 1, 1);
lamp.setIntensity(1.0);
lamp.setRange(10);
```

### Spot Light

```javascript
const spot = scene.createLight('spot', 'spot');
spot.setPosition(0, 10, 0);
spot.setDirection(0, -1, 0);
spot.setColor(1, 1, 1);
spot.setIntensity(2.0);
spot.setRange(20);
```

---

## Camera Controls

### Setting Camera Position

```javascript
const camera = scene.createCamera('main');
camera.setPosition(5, 5, 5);
camera.setTarget(0, 0, 0);
```

### Perspective Projection

```javascript
camera.setPerspective(45, 0.1, 1000); // fov, near, far
```

### Orthographic Projection

```javascript
camera.setOrthographic(-10, 10, 10, -10, 0.1, 1000);
```

### Orbit Controls

```javascript
const controls = camera.enableOrbitControls();
controls.setTarget(0, 0, 0);
controls.setDistanceLimits(5, 50);
```

---

## Physics

### Creating Physics World

```javascript
import { PhysicsWorld, RigidBody, Collider } from '@boxuniverse/boxengine';

const world = new PhysicsWorld();
world.setGravity(0, -9.81, 0);
```

### Adding Physics Objects

```javascript
// Dynamic body
const body = RigidBody.dynamic();
body.setMass(1.0);
body.setPosition(0, 10, 0);

// Collider
const collider = Collider.sphere(1.0);

// Add to world
const bodyId = world.addBody(body, collider);
```

### Static Body (Ground)

```javascript
const groundBody = RigidBody.static();
groundBody.setPosition(0, -0.5, 0);

const groundCollider = Collider.box(10, 0.1, 10);
world.addBody(groundBody, groundCollider);
```

### Updating Physics

```javascript
function animate() {
    world.step(1 / 60);
    
    // Update visual positions
    const body = world.getBody(bodyId);
    mesh.setPosition(body.position.x, body.position.y, body.position.z);
    
    engine.render();
    requestAnimationFrame(animate);
}
```

### Raycasting

```javascript
const hit = world.raycast(
    { x: 0, y: 10, z: 0 },  // origin
    { x: 0, y: -1, z: 0 },  // direction
    100                       // max distance
);

if (hit) {
    console.log('Hit at:', hit.point);
    console.log('Normal:', hit.normal);
    console.log('Distance:', hit.distance);
}
```

---

## Animation

### Creating Animations

```javascript
import { Animation, AnimationClip, Keyframe } from '@boxuniverse/boxengine';

// Create clip
const clip = new AnimationClip('rotate');
clip.addKeyframe(new Keyframe(0, { x: 0, y: 0, z: 0 }));
clip.addKeyframe(new Keyframe(1, { x: 0, y: 360, z: 0 }));

// Create animation
const animation = new Animation(clip);
animation.setLooped(true);
animation.setSpeed(1.0);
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

### Animation Controller

```javascript
import { Animator } from '@boxuniverse/boxengine';

const animator = new Animator();
animator.addAnimation('walk', walkClip);
animator.addAnimation('run', runClip);
animator.addAnimation('idle', idleClip);

// Play animation
animator.play('walk');

// Update
animator.update(1 / 60);
```

---

## Particles

### Creating Particle System

```javascript
import { ParticleSystem, ParticleEmitter, ParticleConfig } from '@boxuniverse/boxengine';

const system = new ParticleSystem();
system.setGravity(0, -9.81, 0);
```

### Configuring Emitter

```javascript
const config = new ParticleConfig({
    emissionRate: 10,
    lifetime: 2.0,
    startSpeed: 5.0,
    endSpeed: 0.0,
    startSize: 0.1,
    endSize: 0.01,
    startColor: [1, 1, 1, 1],
    endColor: [1, 1, 1, 0],
    shape: 'cone',
    shapeRadius: 1.0,
    gravityModifier: 1.0,
    maxParticles: 1000,
});

const emitter = new ParticleEmitter(config);
emitter.setPosition(0, 0, 0);
system.addEmitter(emitter);
```

### Updating Particles

```javascript
function animate() {
    system.update(1 / 60);
    
    const particles = system.particles();
    // Render particles...
    
    engine.render();
    requestAnimationFrame(animate);
}
```

---

## Loading BoxUniverse Scenes

### From JSON

```javascript
const sceneData = {
    name: 'My Scene',
    objects: [
        {
            name: 'cube',
            type: 'box',
            position: [0, 1, 0],
            rotation: [0, 0, 0],
            scale: [1, 1, 1],
        },
    ],
    lights: [
        {
            name: 'sun',
            type: 'directional',
            direction: [0.5, 1, 0.3],
            color: [1, 0.95, 0.8],
            intensity: 1.5,
        },
    ],
    cameras: [
        {
            name: 'main',
            position: [5, 5, 5],
            target: [0, 0, 0],
            fov: 45,
        },
    ],
};

engine.loadSceneFromJson(JSON.stringify(sceneData));
```

### From File

```javascript
// Load .boxgame file
const scene = await engine.loader.loadBoxGame('scene.boxgame');

// Load .boxscene file
const scene = await engine.loader.loadBoxScene('scene.boxscene');
```

---

## PHP Integration

### PHP Setup

```php
<?php
use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

$engine = new Engine('canvas3d', [
    'backend' => 'auto',
    'antialias' => true,
]);
```

### Building Scenes in PHP

```php
$scene = $engine->scene()
    ->name('My Scene')
    ->addDirectionalLight('sun', [0.5, 1, 0.3], [1, 0.95, 0.8], 1.5)
    ->addPointLight('lamp', [0, 5, 0], [1, 1, 1], 1.0)
    ->addBox('ground', [20, 0.1, 20], [0, -0.05, 0])
    ->addSphere('ball', 0.5, [0, 1, 0])
    ->addCylinder('column', 0.3, 3, [-3, 1.5, 0])
    ->setCamera([10, 8, 10], [0, 0, 0], 45);
```

### Rendering HTML

```php
// Full page
echo $engine->renderPage($scene, ['title' => 'My 3D Scene']);

// Just the canvas
echo $engine->renderCanvas(['width' => 800, 'height' => 600]);

// JavaScript initialization
echo $engine->renderInitScript();

// Scene data for AJAX
echo $scene->toJson();
```

---

## Performance Tips

### 1. Use WebGPU When Available

```javascript
const engine = new BoxEngine('canvas', {
    backend: 'webgpu', // or 'auto'
});
```

### 2. Enable Instancing

For many similar objects, use instanced rendering:

```javascript
// Create instance buffer
const instances = [];
for (let i = 0; i < 1000; i++) {
    instances.push({
        position: [Math.random() * 100, 0, Math.random() * 100],
    });
}
```

### 3. Use LOD (Level of Detail)

```javascript
const lodGroup = mesh.createLodGroup();
lodGroup.addLevel(highDetailMesh, 0, 10);    // 0-10 units
lodGroup.addLevel(mediumDetailMesh, 10, 50);  // 10-50 units
lodGroup.addLevel(lowDetailMesh, 50, 100);    // 50-100 units
```

### 4. Optimize Physics

```javascript
// Use simple colliders
const collider = Collider.box(1, 1, 1); // Faster than sphere

// Reduce physics updates
if (frameCount % 2 === 0) {
    world.step(1 / 30);
}
```

### 5. Reduce Draw Calls

- Combine meshes when possible
- Use texture atlases
- Batch similar materials

### 6. Memory Management

```javascript
// Remove unused objects
scene.removeObject('old-object');

// Clear scene
scene.clear();

// Destroy engine when done
engine.destroy();
```

---

## Next Steps

- Read the [API Reference](API.md)
- Check out the [Examples](../examples/)
- Join our [Community](https://discord.gg/boxuniverse)

Happy coding!
