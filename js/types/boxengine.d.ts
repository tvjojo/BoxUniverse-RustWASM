/**
 * BoxEngine TypeScript 类型定义
 */

// ==================== 核心类型 ====================

export interface Vec3 {
  x: number;
  y: number;
  z: number;
}

export interface Vec4 {
  x: number;
  y: number;
  z: number;
  w: number;
}

export interface Color {
  r: number;
  g: number;
  b: number;
  a: number;
}

export interface Mat4 {
  elements: Float32Array;
}

// ==================== 引擎配置 ====================

export interface EngineOptions {
  backend?: 'webgpu' | 'webgl' | 'auto';
  antialias?: boolean;
  alpha?: boolean;
  pixelRatio?: number;
  debug?: boolean;
  maxFps?: number;
}

// ==================== 场景类型 ====================

export interface SceneOptions {
  name?: string;
  backgroundColor?: [number, number, number, number];
}

export interface SceneObjectOptions {
  name: string;
  position?: Vec3;
  rotation?: Vec3;
  scale?: Vec3;
  visible?: boolean;
}

// ==================== 相机类型 ====================

export type CameraType = 'perspective' | 'orthographic';

export interface CameraOptions {
  name?: string;
  type?: CameraType;
  fov?: number;
  near?: number;
  far?: number;
  position?: Vec3;
  target?: Vec3;
}

// ==================== 灯光类型 ====================

export type LightType = 'directional' | 'point' | 'spot';

export interface LightOptions {
  name?: string;
  type?: LightType;
  color?: [number, number, number];
  intensity?: number;
  position?: Vec3;
  direction?: Vec3;
  range?: number;
  spotAngle?: number;
}

// ==================== 材质类型 ====================

export interface MaterialOptions {
  name?: string;
  color?: [number, number, number, number];
  roughness?: number;
  metallic?: number;
  emissive?: [number, number, number];
  emissiveIntensity?: number;
  opacity?: number;
  transparent?: boolean;
  wireframe?: boolean;
}

// ==================== 几何体类型 ====================

export type GeometryType = 'box' | 'sphere' | 'plane' | 'cylinder' | 'cone' | 'torus';

export interface GeometryOptions {
  type?: GeometryType;
  width?: number;
  height?: number;
  depth?: number;
  radius?: number;
  widthSegments?: number;
  heightSegments?: number;
  radialSegments?: number;
  tubularSegments?: number;
}

// ==================== 物理类型 ====================

export type BodyType = 'static' | 'dynamic' | 'kinematic';

export interface PhysicsConfig {
  gravity?: Vec3;
  timeStep?: number;
  maxSubSteps?: number;
  solverIterations?: number;
}

export interface RigidBodyOptions {
  type?: BodyType;
  mass?: number;
  restitution?: number;
  friction?: number;
  useGravity?: boolean;
}

export type ColliderShape = 'sphere' | 'box' | 'capsule' | 'cylinder' | 'plane';

export interface ColliderOptions {
  shape: ColliderShape;
  radius?: number;
  halfExtents?: Vec3;
  height?: number;
  isTrigger?: boolean;
}

export interface CollisionEvent {
  bodyA: number;
  bodyB: number;
  contactPoint: Vec3;
  contactNormal: Vec3;
  penetrationDepth: number;
}

export interface RaycastHit {
  distance: number;
  point: Vec3;
  normal: Vec3;
}

// ==================== 动画类型 ====================

export type InterpolationType = 'linear' | 'step' | 'smooth';

export interface Keyframe {
  time: number;
  value: Vec3;
  tangentIn?: Vec3;
  tangentOut?: Vec3;
}

export interface AnimationClipOptions {
  name: string;
  keyframes: Keyframe[];
  looped?: boolean;
  speed?: number;
}

// ==================== 粒子类型 ====================

export type ParticleShape = 'point' | 'circle' | 'sphere' | 'cone' | 'box';

export interface ParticleConfig {
  emissionRate?: number;
  lifetime?: number;
  startSpeed?: number;
  endSpeed?: number;
  startSize?: number;
  endSize?: number;
  startColor?: [number, number, number, number];
  endColor?: [number, number, number, number];
  shape?: ParticleShape;
  shapeRadius?: number;
  gravityModifier?: number;
  maxParticles?: number;
}

export interface ParticleEmitterOptions {
  position?: Vec3;
  rotation?: Vec3;
  config?: ParticleConfig;
  active?: boolean;
}

// ==================== 资源加载类型 ====================

export interface LoadOptions {
  loadTextures?: boolean;
  loadAnimations?: boolean;
  loadAudio?: boolean;
}

export interface LoadedScene {
  name: string;
  objects: LoadedObject[];
  lights: LoadedLight[];
  cameras: LoadedCamera[];
}

export interface LoadedObject {
  name: string;
  position: [number, number, number];
  rotation: [number, number, number];
  scale: [number, number, number];
  mesh?: string;
  material?: string;
}

export interface LoadedLight {
  name: string;
  type: string;
  position: [number, number, number];
  direction: [number, number, number];
  color: [number, number, number];
  intensity: number;
}

export interface LoadedCamera {
  name: string;
  position: [number, number, number];
  target: [number, number, number];
  fov: number;
}

// ==================== 事件类型 ====================

export type EventType = 
  | 'init'
  | 'update'
  | 'render'
  | 'resize'
  | 'destroy'
  | 'collision'
  | 'animationStart'
  | 'animationEnd'
  | 'particleEmit';

export interface EventData {
  type: EventType;
  timestamp: number;
  data?: any;
}

export type EventCallback = (event: EventData) => void;
