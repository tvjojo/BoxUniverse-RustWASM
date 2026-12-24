/**
 * three.js-compatible facade (P1-E). Everything here is a thin, dependency-
 * free reimplementation of the three.js API surface BoxUniverse supports; the
 * actual rendering and physics stay inside the Rust/WASM engine.
 */

export { Color, toLinearRGB } from './color.js';
export type { ColorRepresentation } from './color.js';
export { Clock, Euler, MathUtils, Matrix4, Quaternion, Vector2, Vector3 } from './math.js';
export type { EulerOrder } from './math.js';
export {
  Box3,
  Frustum,
  Matrix3,
  Plane,
  Ray,
  Sphere,
  Spherical,
  Vector4,
} from './geometry.js';
export { EventDispatcher } from './events.js';
export type { EventListener } from './events.js';
export { Layers } from './layers.js';
export { Group, Mesh, Object3D, Scene } from './Object3D.js';
export type { Object3DRenderHook } from './Object3D.js';
export { LOD } from './LOD.js';
export type { LODLevel } from './LOD.js';
export { CSS2DObject, CSS2DRenderer } from './css2d.js';
export type { CSS2DRendererParameters } from './css2d.js';
export {
  CatmullRomCurve3,
  CubicBezierCurve,
  CubicBezierCurve3,
  Curve,
  CurvePath,
  EllipseCurve,
  LineCurve,
  LineCurve3,
  Path,
  QuadraticBezierCurve,
  QuadraticBezierCurve3,
  Shape,
  SplineCurve,
} from './curves.js';
export type { CatmullRomCurveType, CurvePoint } from './curves.js';
export {
  BufferAttribute,
  BufferGeometry,
  ExtrudeGeometry,
  LatheGeometry,
  ShapeGeometry,
  TubeGeometry,
} from './geometries.js';
export type {
  BufferAttributeArray,
  ExtrudeGeometryOptions,
  UploadableGeometryData,
} from './geometries.js';
export {
  BackSide,
  DoubleSide,
  FrontSide,
  Material,
  MeshBasicMaterial,
  MeshLambertMaterial,
  MeshPhongMaterial,
  MeshStandardMaterial,
} from './materials.js';
export type { MaterialParameters } from './materials.js';
export {
  CanvasTexture,
  ClampToEdgeWrapping,
  DataTexture,
  LinearFilter,
  LinearMipmapLinearFilter,
  LinearMipmapNearestFilter,
  MirroredRepeatWrapping,
  NearestFilter,
  NearestMipmapLinearFilter,
  NearestMipmapNearestFilter,
  RepeatWrapping,
  Texture,
  TextureLoader,
  VideoTexture,
  filterModeName,
  flipRows,
  texturePixels,
  uploadPixels,
  wrapModeName,
} from './textures.js';
export type { TextureImage, TexturePixels, VideoTextureOptions } from './textures.js';
export {
  Cache,
  DefaultLoadingManager,
  FileLoader,
  ImageLoader,
  Loader,
  LoadingManager,
} from './loaders.js';
export type { LoaderResponseType, LoadingManagerURLModifier } from './loaders.js';
export {
  AmbientLight,
  DirectionalLight,
  HemisphereLight,
  Light,
  PointLight,
  SpotLight,
} from './lights.js';
export { Camera, OrthographicCamera, PerspectiveCamera } from './cameras.js';
export {
  FlyControls,
  MOUSE,
  MapControls,
  OrbitControls,
  PointerLockControls,
  TOUCH,
} from './controls.js';
export type {
  ControlEvent,
  MouseButtons,
  TouchActions,
} from './controls.js';
export {
  AdditiveAnimationBlendMode,
  AnimationAction,
  AnimationClip,
  AnimationMixer,
  ColorKeyframeTrack,
  InterpolateDiscrete,
  InterpolateLinear,
  InterpolateSmooth,
  KeyframeTrack,
  LoopOnce,
  LoopPingPong,
  LoopRepeat,
  NormalAnimationBlendMode,
  NumberKeyframeTrack,
  QuaternionKeyframeTrack,
  VectorKeyframeTrack,
  WrapAroundEnding,
  ZeroCurvatureEnding,
  ZeroSlopeEnding,
} from './animation.js';
export type {
  AnimationMixerEvent,
  InterpolationLike,
  LoopMode,
} from './animation.js';
export { CompatBridge, engineName } from './bridge.js';
export type { BoxEngine } from './bridge.js';
export { BatchedMesh } from './BatchedMesh.js';
export { InstancedMesh } from './InstancedMesh.js';
export { Raycaster, setRaycastEngine } from './Raycaster.js';
export type { Intersection, RaycasterEngine } from './Raycaster.js';
export {
  ACESFilmicToneMapping,
  CineonToneMapping,
  LinearToneMapping,
  NoToneMapping,
  ReinhardToneMapping,
  WebGLRenderer,
  parseColor,
  setEngineFactory,
} from './renderer.js';
export type {
  BloomSettings,
  DofSettings,
  EngineFactory,
  EnvironmentFacade,
  FxaaSettings,
  OutlineSettings,
  PostProcessingFacade,
  RendererEngine,
  SsaoSettings,
  VignetteSettings,
  WebGLRendererParameters,
} from './renderer.js';
