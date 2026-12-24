# BoxEngine API Reference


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


## Table of Contents

- [BoxEngine](#boxengine)
- [Scene](#scene)
- [SceneObject](#sceneobject)
- [Mesh](#mesh)
- [Camera](#camera)
- [Light](#light)
- [Material](#material)
- [Geometry](#geometry)
- [PhysicsWorld](#physicsworld)
- [RigidBody](#rigidbody)
- [Collider](#collider)
- [Animation](#animation)
- [Animator](#animator)
- [ParticleSystem](#particlesystem)

---

## BoxEngine

Main engine class that manages the rendering pipeline, scenes, and resources.

### Constructor

```typescript
new BoxEngine(canvasId: string, options?: EngineOptions)
```

**Parameters:**
- `canvasId` - The ID of the canvas element
- `options` - Optional configuration object

**Example:**
```javascript
const engine = new BoxEngine('canvas', {
    backend: 'webgpu',
    antialias: true,
    debug: false,
});
```

### Methods

#### initialize()

Initializes the engine. Must be called before any other method.

```typescript
async initialize(): Promise<void>
```

#### createScene()

Creates a new scene.

```typescript
createScene(name?: string): Scene
```

**Parameters:**
- `name` - Optional scene name (default: 'default')

**Returns:** The created scene

#### render()

Renders a frame.

```typescript
render(): void
```

#### resize()

Resizes the renderer.

```typescript
resize(width: number, height: number): void
```

**Parameters:**
- `width` - New width in pixels
- `height` - New height in pixels

#### destroy()

Destroys the engine and releases all resources.

```typescript
destroy(): void
```

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `scene` | `SceneManager` | Scene manager |
| `camera` | `CameraManager` | Camera manager |
| `loader` | `AssetLoader` | Asset loader |

---

## Scene

Manages 3D objects, lights, and cameras.

### Methods

#### createMesh()

Creates a new mesh object.

```typescript
createMesh(name: string): Mesh
```

**Parameters:**
- `name` - Object name

**Returns:** The created mesh

#### createCamera()

Creates a new camera.

```typescript
createCamera(name: string): Camera
```

**Parameters:**
- `name` - Camera name

**Returns:** The created camera

#### createLight()

Creates a new light.

```typescript
createLight(name: string, type: LightType): Light
```

**Parameters:**
- `name` - Light name
- `type` - Light type ('directional', 'point', 'spot')

**Returns:** The created light

#### getObject()

Gets an object by name.

```typescript
getObject(name: string): SceneObject | null
```

#### removeObject()

Removes an object by name.

```typescript
removeObject(name: string): void
```

#### objectCount()

Gets the number of objects in the scene.

```typescript
objectCount(): number
```

---

## SceneObject

Base class for all objects in the scene.

### Methods

#### setPosition()

Sets the object's position.

```typescript
setPosition(x: number, y: number, z: number): void
```

#### setRotation()

Sets the object's rotation (in degrees).

```typescript
setRotation(x: number, y: number, z: number): void
```

#### setScale()

Sets the object's scale.

```typescript
setScale(x: number, y: number, z: number): void
```

#### getPosition()

Gets the object's position.

```typescript
getPosition(): Vec3
```

#### getRotation()

Gets the object's rotation.

```typescript
getRotation(): Vec3
```

#### getScale()

Gets the object's scale.

```typescript
getScale(): Vec3
```

#### setVisible()

Sets the object's visibility.

```typescript
setVisible(visible: boolean): void
```

#### isVisible()

Checks if the object is visible.

```typescript
isVisible(): boolean
```

---

## Mesh

A 3D mesh object with geometry and material.

### Methods

#### setMaterial()

Sets the mesh material.

```typescript
setMaterial(material: Material): void
```

#### setGeometry()

Sets the mesh geometry.

```typescript
setGeometry(geometry: Geometry): void
```

---

## Camera

Camera for viewing the scene.

### Methods

#### setPosition()

Sets the camera position.

```typescript
setPosition(x: number, y: number, z: number): void
```

#### setTarget()

Sets the camera target point.

```typescript
setTarget(x: number, y: number, z: number): void
```

#### setPerspective()

Sets perspective projection.

```typescript
setPerspective(fov: number, near: number, far: number): void
```

**Parameters:**
- `fov` - Field of view in degrees
- `near` - Near clipping plane
- `far` - Far clipping plane

#### setOrthographic()

Sets orthographic projection.

```typescript
setOrthographic(left: number, right: number, top: number, bottom: number): void
```

#### enableOrbitControls()

Enables orbit camera controls.

```typescript
enableOrbitControls(): OrbitControls
```

---

## Light

Light source for illuminating the scene.

### Methods

#### setColor()

Sets the light color.

```typescript
setColor(r: number, g: number, b: number): void
```

#### setIntensity()

Sets the light intensity.

```typescript
setIntensity(intensity: number): void
```

#### setDirection()

Sets the light direction (for directional and spot lights).

```typescript
setDirection(x: number, y: number, z: number): void
```

#### setRange()

Sets the light range (for point and spot lights).

```typescript
setRange(range: number): void
```

---

## Material

Material for rendering meshes.

### Static Methods

#### Material.standard()

Creates a standard PBR material.

```typescript
Material.standard(options?: StandardMaterialOptions): Material
```

#### Material.basic()

Creates a basic material (no lighting).

```typescript
Material.basic(color: Color): Material
```

### Methods

#### setColor()

Sets the base color.

```typescript
setColor(color: Color): void
```

#### setRoughness()

Sets the roughness (0-1).

```typescript
setRoughness(roughness: number): void
```

#### setMetallic()

Sets the metallic value (0-1).

```typescript
setMetallic(metallic: number): void
```

---

## Geometry

Geometric shapes for meshes.

### Static Methods

#### Geometry.box()

Creates a box geometry.

```typescript
Geometry.box(width: number, height: number, depth: number): Geometry
```

#### Geometry.sphere()

Creates a sphere geometry.

```typescript
Geometry.sphere(radius: number, widthSegments?: number, heightSegments?: number): Geometry
```

#### Geometry.plane()

Creates a plane geometry.

```typescript
Geometry.plane(width: number, height: number): Geometry
```

#### Geometry.cylinder()

Creates a cylinder geometry.

```typescript
Geometry.cylinder(radiusTop: number, radiusBottom: number, height: number): Geometry
```

#### Geometry.cone()

Creates a cone geometry.

```typescript
Geometry.cone(radius: number, height: number): Geometry
```

#### Geometry.torus()

Creates a torus geometry.

```typescript
Geometry.torus(radius: number, tube: number): Geometry
```

---

## PhysicsWorld

Physics simulation world.

### Methods

#### setGravity()

Sets the gravity vector.

```typescript
setGravity(x: number, y: number, z: number): void
```

#### addBody()

Adds a rigid body to the world.

```typescript
addBody(body: RigidBody, collider: Collider): number
```

**Returns:** Body ID

#### removeBody()

Removes a rigid body.

```typescript
removeBody(id: number): RigidBody | null
```

#### step()

Advances the simulation by one time step.

```typescript
step(deltaTime: number): void
```

#### raycast()

Performs a raycast.

```typescript
raycast(origin: Vec3, direction: Vec3, maxDistance: number): RaycastHit | null
```

---

## RigidBody

Rigid body for physics simulation.

### Static Methods

#### RigidBody.dynamic()

Creates a dynamic rigid body.

```typescript
RigidBody.dynamic(): RigidBody
```

#### RigidBody.static()

Creates a static rigid body.

```typescript
RigidBody.static(): RigidBody
```

#### RigidBody.kinematic()

Creates a kinematic rigid body.

```typescript
RigidBody.kinematic(): RigidBody
```

### Methods

#### setPosition()

Sets the body position.

```typescript
setPosition(x: number, y: number, z: number): void
```

#### setVelocity()

Sets the body velocity.

```typescript
setVelocity(x: number, y: number, z: number): void
```

#### setMass()

Sets the body mass.

```typescript
setMass(mass: number): void
```

#### applyForce()

Applies a force to the body.

```typescript
applyForce(x: number, y: number, z: number): void
```

#### applyImpulse()

Applies an impulse to the body.

```typescript
applyImpulse(x: number, y: number, z: number): void
```

---

## Collider

Collision shape for physics bodies.

### Static Methods

#### Collider.sphere()

Creates a sphere collider.

```typescript
Collider.sphere(radius: number): Collider
```

#### Collider.box()

Creates a box collider.

```typescript
Collider.box(halfX: number, halfY: number, halfZ: number): Collider
```

#### Collider.capsule()

Creates a capsule collider.

```typescript
Collider.capsule(radius: number, height: number): Collider
```

#### Collider.cylinder()

Creates a cylinder collider.

```typescript
Collider.cylinder(radius: number, height: number): Collider
```

#### Collider.plane()

Creates a plane collider.

```typescript
Collider.plane(normal: Vec3, distance: number): Collider
```

---

## Animation

Keyframe animation.

### Constructor

```typescript
new Animation(clip: AnimationClip)
```

### Methods

#### play()

Starts playing the animation.

```typescript
play(): void
```

#### pause()

Pauses the animation.

```typescript
pause(): void
```

#### stop()

Stops the animation.

```typescript
stop(): void
```

#### setSpeed()

Sets the playback speed.

```typescript
setSpeed(speed: number): void
```

#### setLooped()

Sets whether the animation loops.

```typescript
setLooped(looped: boolean): void
```

#### update()

Updates the animation.

```typescript
update(deltaTime: number): void
```

#### currentValue()

Gets the current animation value.

```typescript
currentValue(): Vec3
```

---

## Animator

Animation controller with multiple animations.

### Methods

#### addAnimation()

Adds an animation clip.

```typescript
addAnimation(name: string, clip: AnimationClip): void
```

#### play()

Plays an animation by name.

```typescript
play(name: string): void
```

#### pause()

Pauses the current animation.

```typescript
pause(): void
```

#### stop()

Stops the current animation.

```typescript
stop(): void
```

#### update()

Updates all animations.

```typescript
update(deltaTime: number): void
```

---

## ParticleSystem

Particle system for visual effects.

### Methods

#### setGravity()

Sets the gravity for particles.

```typescript
setGravity(x: number, y: number, z: number): void
```

#### addEmitter()

Adds a particle emitter.

```typescript
addEmitter(emitter: ParticleEmitter): number
```

#### removeEmitter()

Removes a particle emitter.

```typescript
removeEmitter(index: number): void
```

#### update()

Updates the particle system.

```typescript
update(deltaTime: number): void
```

#### particleCount()

Gets the current number of particles.

```typescript
particleCount(): number
```

---

## Types

### Vec3

```typescript
interface Vec3 {
    x: number;
    y: number;
    z: number;
}
```

### Color

```typescript
interface Color {
    r: number;
    g: number;
    b: number;
    a: number;
}
```

### EngineOptions

```typescript
interface EngineOptions {
    backend?: 'webgpu' | 'webgl' | 'auto';
    antialias?: boolean;
    alpha?: boolean;
    pixelRatio?: number;
    debug?: boolean;
    maxFps?: number;
}
```

### LightType

```typescript
type LightType = 'directional' | 'point' | 'spot';
```

### BodyType

```typescript
type BodyType = 'static' | 'dynamic' | 'kinematic';
```

### ColliderShape

```typescript
type ColliderShape = 'sphere' | 'box' | 'capsule' | 'cylinder' | 'plane';
```
