/**
 * Node SDK entry point (`@boxuniverse/boxengine/node`).
 *
 * Everything here is Node-only: the scene builder and page generator are
 * re-exported for convenience, and the asset policy helpers touch `node:fs`
 * and the network. Browser bundles must import from the package root instead.
 */

export {
  SceneBuilder,
  BoxSceneError,
  renderPage,
} from '../sdk/scene.js';
export { BoxSceneLoadError, loadBoxScene } from '../sdk/load.js';
export type {
  BoxSceneAsset,
  BoxSceneLoadEngine,
  BoxSceneLoadOptions,
  BoxSceneLoadReport,
  TexturePixels,
} from '../sdk/load.js';
export type {
  AssetOptions,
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
} from '../sdk/scene.js';

export {
  AssetError,
  DEFAULT_ALLOWED_EXTENSIONS,
  fetchAsset,
  isPrivateHost,
  readLocalAsset,
  readSceneAssets,
  resolveAssetPath,
} from './assets.js';
export type { AssetErrorCode, AssetPolicy, ResolvedAsset } from './assets.js';