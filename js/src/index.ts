/**
 * BoxEngine: High-performance 3D engine for web
 *
 * @packageDocumentation
 */

// Core
export { BoxEngine } from './BoxEngine.js';
export { Scene } from './Scene.js';
export { Camera } from './Camera.js';
export { Renderer } from './Renderer.js';
export { WebGLRenderer } from './WebGLRenderer.js';

// Objects
export { Mesh } from './Mesh.js';
export { Material } from './Material.js';
export { Light } from './Light.js';
export { Geometry } from './Geometry.js';

// Scene Graph
export { SceneNode } from './SceneNode.js';

// Textures
export { Texture } from './Texture.js';
export { TextureLoader } from './TextureLoader.js';
export { LoadingManager } from './LoadingManager.js';
export type {
  LoadingFetch,
  LoadingManagerOptions,
  LoadingProgress,
  LoadingSummary,
} from './LoadingManager.js';
export { GltfWorkerClient } from './GltfWorkerClient.js';
export type { GltfWorkerLike, PreparedGltf } from './GltfWorkerClient.js';

// Shaders
export { Shader } from './Shader.js';
export { ShaderSources } from './shaders/index.js';

// Input
export { InputManager } from './InputManager.js';

// Diagnostics
export { Inspector, collectInspector, formatInspectorLines, formatBytes } from './inspector/index.js';
export type {
  InspectorArray,
  InspectorEngine,
  InspectorOptions,
  InspectorSnapshot,
} from './inspector/index.js';

// Controls
export { OrbitControls } from './controls/OrbitControls.js';
export { PointerLockControls } from './controls/PointerLockControls.js';
export { FlyControls } from './controls/FlyControls.js';

// Audio
export { AudioManager, AudioSource } from './AudioManager.js';

// Post-processing
export { EffectComposer } from './postprocessing/EffectComposer.js';
export { BloomPass } from './postprocessing/BloomPass.js';
export { FXAAPass } from './postprocessing/FXAAPass.js';
export { VignettePass } from './postprocessing/VignettePass.js';
export { OutlinePass } from './postprocessing/OutlinePass.js';

// Enhanced Features
export { StandardMaterial, MaterialPresets } from './StandardMaterial.js';
export { Raycaster } from './Raycaster.js';
export { TweenManager, TweenController, Easing, AnimationClip, AnimationMixer } from './Animation.js';
export { InstancedMesh, InstancedPresets } from './InstancedMesh.js';
export { BatchedMesh } from './compat/BatchedMesh.js';
export { EventSystem, EventMixin } from './EventSystem.js';
export { ParticleSystem, ParticleEmitter, ParticlePresets } from './ParticleSystem.js';

// Performance Features
export { Frustum, CullingSystem } from './FrustumCulling.js';
export { ObjectPool, Vec3Pool, Mat4Pool, AutoPool, MeshPool } from './ObjectPool.js';
export { ShaderCache, MaterialCache } from './ShaderCache.js';
export { GeometryMerger, StaticGeometry } from './GeometryMerger.js';
export { LODObject, LODManager, LODPresets } from './LOD.js';

// Math
export { Vec3 } from './math/Vec3.js';
export { Mat4 } from './math/Mat4.js';
export { Color } from './math/Color.js';

// .boxscene format (P2-D1) + scene SDK (P2-D3)
export {
  BOXSCENE_VERSION,
  codes as boxsceneCodes,
  geometryMeshName,
  geometryScale,
  invalidId,
  parseHexColor,
  unsafeAssetUrl,
  unsafeBaseUrl,
  validateBoxScene,
  validateBoxSceneJson,
} from './format/boxscene.js';
export type { Issue, IssueCode, Validation } from './format/boxscene.js';
export { BoxSceneError, SceneBuilder, renderPage } from './sdk/scene.js';
export {
  BoxSceneLoadError,
  boxSceneTextureAssets,
  loadBoxScene,
  resolveBoxSceneAssetUrl,
} from './sdk/load.js';
export type {
  BoxSceneAsset,
  BoxSceneLoadEngine,
  BoxSceneLoadErrorCode,
  BoxSceneLoadOptions,
  BoxSceneLoadReport,
  BoxSceneSource,
  LoadedTextureInfo,
  TexturePixels,
} from './sdk/load.js';
export type {
  BoxSceneCamera,
  BoxSceneData,
  BoxSceneLight,
  BoxSceneNode,
  SceneCameraOptions,
  LightKind,
  SceneLightOptions,
  MaterialKind,
  SceneMaterialOptions,
  NodeOptions,
  PageOptions,
  Vec3Tuple,
} from './sdk/scene.js';

// Types
export type {
  EngineOptions,
  SceneOptions,
  CameraOptions,
  LightOptions,
  MaterialOptions,
  GeometryOptions,
} from './types.js';

export type { InputEventType, InputCallback } from './InputManager.js';
export type { TextureWrap, TextureFilter } from './Texture.js';
export type { AudioState } from './AudioManager.js';
export type { PostPass } from './postprocessing/EffectComposer.js';
