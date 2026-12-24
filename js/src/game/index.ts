/**
 * BoxEngine game runtime (`@boxuniverse/boxengine/game`).
 *
 * Small, dependency-free TypeScript building blocks for browser games on top
 * of the engine/compat layer. Nothing here touches WebGL or imports the WASM
 * package; pass your renderer/camera/scene into the callbacks.
 */

export { GameLoop } from './GameLoop.js';
export type {
  GameLoopCallbacks,
  GameLoopOptions,
  GameLoopScheduler,
} from './GameLoop.js';

export { ActionInput } from './ActionInput.js';
export type {
  ActionInputOptions,
  ActionInputTarget,
  AxisBinding,
  KeyboardEventLike,
} from './ActionInput.js';

export { KinematicCharacter } from './KinematicCharacter.js';
export type {
  BoxCollider,
  CharacterBounds,
  CharacterCollider,
  CircleCollider,
  KinematicCharacterOptions,
} from './KinematicCharacter.js';

export { FollowCamera } from './FollowCamera.js';
export type { FollowCameraOptions, Vector3Like } from './FollowCamera.js';

export { GameSession } from './GameSession.js';
export type { GameSessionOptions, GameStatus } from './GameSession.js';

export { SaveStore, createMemoryStorage } from './SaveStore.js';
export type { SaveStoreOptions, StorageLike } from './SaveStore.js';
