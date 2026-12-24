/**
 * Keyframe animation for the compatibility layer.
 *
 * A compact, dependency-free implementation of the three.js animation core:
 * `AnimationClip` holds `KeyframeTrack`s (`Number`, `Vector`, `Quaternion`,
 * `Color`), `AnimationMixer` binds them to scene-graph nodes/materials/lights
 * and `AnimationAction` controls playback (loop modes, weights, fades,
 * cross-fades and `finished`/`loop` events).
 *
 * Everything happens in JS on the compat scene graph; the bridge picks up the
 * mutated transforms/material/light fields on the next render. No GL calls and
 * no WASM growth are involved.
 */

import { Color } from './color.js';
import { MathUtils, Quaternion } from './math.js';
import { Object3D } from './Object3D.js';

// ---------------------------------------------------------------------------
// Constants (three.js numeric values)
// ---------------------------------------------------------------------------

export const InterpolateDiscrete = 0;
export const InterpolateLinear = 1;
export const InterpolateSmooth = 2;

export const LoopOnce = 2200;
export const LoopRepeat = 2201;
export const LoopPingPong = 2202;

export const ZeroCurvatureEnding = 0;
export const ZeroSlopeEnding = 1;
export const WrapAroundEnding = 2;

export const NormalAnimationBlendMode = 2500;
export const AdditiveAnimationBlendMode = 2501;

export type InterpolationLike = number | 'discrete' | 'linear' | 'smooth';

export type LoopMode = typeof LoopOnce | typeof LoopRepeat | typeof LoopPingPong;

function normalizeInterpolation(interpolation: InterpolationLike | undefined): number {
  if (typeof interpolation === 'number') {
    if (
      interpolation === InterpolateDiscrete ||
      interpolation === InterpolateLinear ||
      interpolation === InterpolateSmooth
    ) {
      return interpolation;
    }
    return InterpolateLinear;
  }
  switch (interpolation) {
    case 'discrete':
      return InterpolateDiscrete;
    case 'smooth':
      return InterpolateSmooth;
    case 'linear':
    default:
      return InterpolateLinear;
  }
}

function toFloat32(values: ArrayLike<number>): Float32Array {
  if (values instanceof Float32Array) return new Float32Array(values);
  return Float32Array.from(values);
}

function euclideanModulo(value: number, modulus: number): number {
  return ((value % modulus) + modulus) % modulus;
}

function smoothAlpha(alpha: number): number {
  return alpha * alpha * (3 - 2 * alpha);
}

// ---------------------------------------------------------------------------
// Keyframe tracks
// ---------------------------------------------------------------------------

/** Base class for keyframe tracks. `times` has one entry per keyframe. */
export class KeyframeTrack {
  readonly name: string;
  readonly times: Float32Array;
  readonly values: Float32Array;
  readonly valueSize: number;
  interpolation: number;

  constructor(
    name: string,
    times: ArrayLike<number>,
    values: ArrayLike<number>,
    interpolation: InterpolationLike = InterpolateLinear,
    valueSize = 1,
  ) {
    if (typeof name !== 'string' || name.length === 0) {
      throw new Error('KeyframeTrack: name must be a non-empty string');
    }
    if (!Number.isInteger(valueSize) || valueSize < 1) {
      throw new Error(`KeyframeTrack: invalid valueSize ${String(valueSize)}`);
    }
    this.name = name;
    this.times = toFloat32(times);
    this.values = toFloat32(values);
    this.valueSize = valueSize;
    this.interpolation = normalizeInterpolation(interpolation);
    if (this.times.length === 0) {
      throw new Error(`KeyframeTrack '${name}': times must not be empty`);
    }
    if (this.values.length % valueSize !== 0) {
      throw new Error(
        `KeyframeTrack '${name}': values length ${this.values.length} is not a multiple of ${valueSize}`,
      );
    }
    if (this.values.length / valueSize < this.times.length) {
      throw new Error(
        `KeyframeTrack '${name}': fewer values (${this.values.length}) than keyframes × valueSize (${this.times.length * valueSize})`,
      );
    }
    for (let i = 1; i < this.times.length; i += 1) {
      if (this.times[i] < this.times[i - 1]) {
        throw new Error(`KeyframeTrack '${name}': times must be sorted ascending`);
      }
    }
  }

  getValueSize(): number {
    return this.valueSize;
  }

  getInterpolation(): number {
    return this.interpolation;
  }

  setInterpolation(interpolation: InterpolationLike): this {
    this.interpolation = normalizeInterpolation(interpolation);
    return this;
  }

  private copyFrame(index: number, out: number[]): void {
    const offset = index * this.valueSize;
    for (let i = 0; i < this.valueSize; i += 1) out[i] = this.values[offset + i];
  }

  /** Sample the track at `time` seconds into `out` (length `valueSize`). */
  sample(time: number, out: number[]): void {
    const count = this.times.length;
    const size = this.valueSize;
    if (time <= this.times[0]) {
      this.copyFrame(0, out);
      return;
    }
    if (time >= this.times[count - 1]) {
      this.copyFrame(count - 1, out);
      return;
    }

    // Largest keyframe index whose time is <= `time`.
    let lo = 0;
    let hi = count - 1;
    while (lo < hi - 1) {
      const mid = (lo + hi) >> 1;
      if (this.times[mid] <= time) lo = mid;
      else hi = mid;
    }

    if (this.interpolation === InterpolateDiscrete) {
      this.copyFrame(lo, out);
      return;
    }

    const t0 = this.times[lo];
    const t1 = this.times[hi];
    let alpha = t1 > t0 ? (time - t0) / (t1 - t0) : 0;
    alpha = Math.max(0, Math.min(1, alpha));
    if (this.interpolation === InterpolateSmooth) alpha = smoothAlpha(alpha);

    if (size === 4) {
      const aOffset = lo * 4;
      const bOffset = hi * 4;
      const qa = new Quaternion(
        this.values[aOffset],
        this.values[aOffset + 1],
        this.values[aOffset + 2],
        this.values[aOffset + 3],
      );
      const qb = new Quaternion(
        this.values[bOffset],
        this.values[bOffset + 1],
        this.values[bOffset + 2],
        this.values[bOffset + 3],
      );
      qa.slerp(qb, alpha);
      out[0] = qa.x;
      out[1] = qa.y;
      out[2] = qa.z;
      out[3] = qa.w;
      return;
    }

    const aOffset = lo * size;
    const bOffset = hi * size;
    for (let i = 0; i < size; i += 1) {
      const a = this.values[aOffset + i];
      const b = this.values[bOffset + i];
      out[i] = a + (b - a) * alpha;
    }
  }

  clone(): KeyframeTrack {
    return new KeyframeTrack(this.name, this.times, this.values, this.interpolation, this.valueSize);
  }
}

/** Scalar keyframes (`opacity`, `intensity`, `position.x`, …). */
export class NumberKeyframeTrack extends KeyframeTrack {
  constructor(
    name: string,
    times: ArrayLike<number>,
    values: ArrayLike<number>,
    interpolation: InterpolationLike = InterpolateLinear,
  ) {
    super(name, times, values, interpolation, 1);
  }

  override clone(): NumberKeyframeTrack {
    return new NumberKeyframeTrack(this.name, this.times, this.values, this.interpolation);
  }
}

/** 3-component keyframes (`position`, `scale`, `rotation`, …). */
export class VectorKeyframeTrack extends KeyframeTrack {
  constructor(
    name: string,
    times: ArrayLike<number>,
    values: ArrayLike<number>,
    interpolation: InterpolationLike = InterpolateLinear,
  ) {
    super(name, times, values, interpolation, 3);
  }

  override clone(): VectorKeyframeTrack {
    return new VectorKeyframeTrack(this.name, this.times, this.values, this.interpolation);
  }
}

/** 4-component unit-quaternion keyframes (interpolated with slerp). */
export class QuaternionKeyframeTrack extends KeyframeTrack {
  constructor(
    name: string,
    times: ArrayLike<number>,
    values: ArrayLike<number>,
    interpolation: InterpolationLike = InterpolateLinear,
  ) {
    super(name, times, values, interpolation, 4);
  }

  override clone(): QuaternionKeyframeTrack {
    return new QuaternionKeyframeTrack(this.name, this.times, this.values, this.interpolation);
  }
}

/** Linear-RGB colour keyframes (`material.color`, `light.color`, …). */
export class ColorKeyframeTrack extends KeyframeTrack {
  constructor(
    name: string,
    times: ArrayLike<number>,
    values: ArrayLike<number>,
    interpolation: InterpolationLike = InterpolateLinear,
  ) {
    super(name, times, values, interpolation, 3);
  }

  override clone(): ColorKeyframeTrack {
    return new ColorKeyframeTrack(this.name, this.times, this.values, this.interpolation);
  }
}

// ---------------------------------------------------------------------------
// AnimationClip
// ---------------------------------------------------------------------------

/** Named collection of tracks with a duration in seconds. */
export class AnimationClip {
  readonly uuid: string;
  name: string;
  duration: number;
  tracks: KeyframeTrack[];

  constructor(name = '', duration = -1, tracks: KeyframeTrack[] = []) {
    this.uuid = MathUtils.generateUUID();
    this.name = name;
    this.tracks = [...tracks];
    this.duration = duration;
    if (this.duration < 0) this.resetDuration();
  }

  /** Recompute `duration` from the last keyframe of every track. */
  resetDuration(): this {
    let duration = 0;
    for (const track of this.tracks) {
      if (track.times.length > 0) {
        duration = Math.max(duration, track.times[track.times.length - 1]);
      }
    }
    this.duration = duration;
    return this;
  }

  clone(): AnimationClip {
    return new AnimationClip(
      this.name,
      this.duration,
      this.tracks.map((track) => track.clone()),
    );
  }

  /** Release track references; safe to call more than once. */
  dispose(): void {
    this.tracks = [];
  }
}

// ---------------------------------------------------------------------------
// Property binding resolution
// ---------------------------------------------------------------------------

type BindingKind = 'scalar' | 'component' | 'vector' | 'color' | 'quaternion';

interface ResolvedBinding {
  holder: Record<string, any>;
  property: string;
  kind: BindingKind;
  /** Component name for `kind === 'component'` (x/y/z/w or r/g/b/a). */
  componentName: string | null;
  /** Component index for array targets. */
  componentIndex: number | null;
  original: number[];
  key: string;
}

interface ParsedTrackName {
  nodeName: string;
  segments: string[];
  component: string | null;
}

function parseTrackName(name: string): ParsedTrackName | null {
  let base = name;
  let component: string | null = null;
  const match = /\[([^\]]+)\]$/.exec(name);
  if (match) {
    component = match[1].trim().toLowerCase();
    base = name.slice(0, match.index);
  }
  const parts = base.split('.').filter((part) => part.length > 0);
  if (parts.length < 2) return null;
  return { nodeName: parts[0], segments: parts.slice(1), component };
}

function componentNumber(spec: string): number | null {
  switch (spec) {
    case 'x':
    case 'r':
    case '0':
      return 0;
    case 'y':
    case 'g':
    case '1':
      return 1;
    case 'z':
    case 'b':
    case '2':
      return 2;
    case 'w':
    case 'a':
    case '3':
      return 3;
    default:
      return null;
  }
}

function componentNameFor(target: any, index: number): string | null {
  if (Array.isArray(target)) return null;
  if (target && typeof target === 'object') {
    if ('r' in target && typeof target.r === 'number' && 'g' in target) {
      return ['r', 'g', 'b', 'a'][index] ?? null;
    }
    if ('x' in target && typeof target.x === 'number') {
      return ['x', 'y', 'z', 'w'][index] ?? null;
    }
  }
  return null;
}

const objectIds = new WeakMap<object, number>();
let nextObjectId = 1;

function objectId(object: object): number {
  let id = objectIds.get(object);
  if (id === undefined) {
    id = nextObjectId++;
    objectIds.set(object, id);
  }
  return id;
}

function resolveTrackBinding(root: Object3D, track: KeyframeTrack): ResolvedBinding | null {
  const parsed = parseTrackName(track.name);
  if (!parsed) return null;
  const node = root.getObjectByName(parsed.nodeName);
  if (!node) return null;

  let holder: any = node;
  for (let i = 0; i < parsed.segments.length - 1; i += 1) {
    const segment = parsed.segments[i];
    if (holder === null || holder === undefined) return null;
    holder = holder[segment];
  }
  if (holder === null || holder === undefined || typeof holder !== 'object') return null;

  const property = parsed.segments[parsed.segments.length - 1];
  if (!(property in holder)) return null;
  const current = holder[property];

  const valueSize = track.valueSize;
  if (valueSize === 1) {
    if (parsed.component !== null) {
      if (current === null || typeof current !== 'object') return null;
      const index = componentNumber(parsed.component);
      if (index === null) return null;
      if (Array.isArray(current)) {
        if (typeof current[index] !== 'number') return null;
        return {
          holder,
          property,
          kind: 'component',
          componentName: null,
          componentIndex: index,
          original: [current[index]],
          key: `${objectId(holder)}:${property}[${index}]`,
        };
      }
      const name = componentNameFor(current, index);
      if (!name || typeof current[name] !== 'number') return null;
      return {
        holder,
        property,
        kind: 'component',
        componentName: name,
        componentIndex: index,
        original: [current[name]],
        key: `${objectId(holder)}:${property}[${name}]`,
      };
    }
    if (typeof current !== 'number') return null;
    return {
      holder,
      property,
      kind: 'scalar',
      componentName: null,
      componentIndex: null,
      original: [current],
      key: `${objectId(holder)}:${property}`,
    };
  }

  if (valueSize === 3) {
    if (current instanceof Color) {
      return {
        holder,
        property,
        kind: 'color',
        componentName: null,
        componentIndex: null,
        original: [current.r, current.g, current.b],
        key: `${objectId(holder)}:${property}`,
      };
    }
    if (
      current !== null &&
      typeof current === 'object' &&
      typeof current.x === 'number' &&
      typeof current.y === 'number' &&
      typeof current.z === 'number' &&
      typeof current.set === 'function'
    ) {
      return {
        holder,
        property,
        kind: 'vector',
        componentName: null,
        componentIndex: null,
        original: [current.x, current.y, current.z],
        key: `${objectId(holder)}:${property}`,
      };
    }
    return null;
  }

  if (valueSize === 4) {
    if (
      current !== null &&
      typeof current === 'object' &&
      typeof current.x === 'number' &&
      typeof current.y === 'number' &&
      typeof current.z === 'number' &&
      typeof current.w === 'number' &&
      typeof current.set === 'function'
    ) {
      return {
        holder,
        property,
        kind: 'quaternion',
        componentName: null,
        componentIndex: null,
        original: [current.x, current.y, current.z, current.w],
        key: `${objectId(holder)}:${property}`,
      };
    }
    return null;
  }

  return null;
}

function writeBinding(binding: ResolvedBinding, values: number[]): void {
  switch (binding.kind) {
    case 'scalar':
      binding.holder[binding.property] = values[0];
      break;
    case 'component': {
      const target = binding.holder[binding.property];
      if (Array.isArray(target)) {
        target[binding.componentIndex as number] = values[0];
      } else if (binding.componentName !== null) {
        target[binding.componentName] = values[0];
      }
      break;
    }
    case 'color':
      binding.holder[binding.property].setRGB(values[0], values[1], values[2]);
      break;
    case 'vector':
      binding.holder[binding.property].set(values[0], values[1], values[2]);
      break;
    case 'quaternion':
      binding.holder[binding.property].set(values[0], values[1], values[2], values[3]);
      break;
    default:
      break;
  }
}

interface Accumulator {
  binding: ResolvedBinding;
  anchor: number[] | null;
  sum: number[];
  totalWeight: number;
}

function accumulate(
  map: Map<string, Accumulator>,
  binding: ResolvedBinding,
  values: number[],
  weight: number,
): void {
  if (weight <= 0) return;
  let accumulator = map.get(binding.key);
  if (!accumulator) {
    accumulator = {
      binding,
      anchor: null,
      sum: new Array<number>(binding.original.length).fill(0),
      totalWeight: 0,
    };
    map.set(binding.key, accumulator);
  }
  const size = binding.original.length;
  let sign = 1;
  if (binding.kind === 'quaternion') {
    if (accumulator.anchor === null) {
      accumulator.anchor = [values[0], values[1], values[2], values[3]];
    } else {
      let dot = 0;
      for (let i = 0; i < 4; i += 1) dot += values[i] * accumulator.anchor[i];
      if (dot < 0) sign = -1;
    }
  }
  for (let i = 0; i < size; i += 1) {
    accumulator.sum[i] += values[i] * weight * sign;
  }
  accumulator.totalWeight += weight;
}

function applyAccumulator(accumulator: Accumulator): void {
  const { binding } = accumulator;
  const size = binding.original.length;
  const total = accumulator.totalWeight;
  if (!(total > 0)) return;

  const values = new Array<number>(size);
  if (total >= 1) {
    for (let i = 0; i < size; i += 1) values[i] = accumulator.sum[i] / total;
  } else {
    let originalSign = 1;
    if (binding.kind === 'quaternion' && accumulator.anchor !== null) {
      let dot = 0;
      for (let i = 0; i < 4; i += 1) dot += binding.original[i] * accumulator.anchor[i];
      if (dot < 0) originalSign = -1;
    }
    const remainder = 1 - total;
    for (let i = 0; i < size; i += 1) {
      values[i] = binding.original[i] * remainder * originalSign + accumulator.sum[i];
    }
  }

  if (binding.kind === 'quaternion') {
    let lengthSq = 0;
    for (let i = 0; i < 4; i += 1) lengthSq += values[i] * values[i];
    if (lengthSq > 1e-12) {
      const inv = 1 / Math.sqrt(lengthSq);
      for (let i = 0; i < 4; i += 1) values[i] *= inv;
    } else {
      values[0] = 0;
      values[1] = 0;
      values[2] = 0;
      values[3] = 1;
    }
  }

  writeBinding(binding, values);
}

// ---------------------------------------------------------------------------
// AnimationAction
// ---------------------------------------------------------------------------

interface TrackBindingState {
  track: KeyframeTrack;
  binding: ResolvedBinding | null;
}

interface FadeState {
  start: number;
  duration: number;
  from: number;
  to: number;
}

/** Playback controller for one clip on one root (three.js `AnimationAction`). */
export class AnimationAction {
  readonly mixer: AnimationMixer;
  readonly clip: AnimationClip;
  readonly root: Object3D;

  loop: number = LoopRepeat;
  repetitions: number = Infinity;
  paused = false;
  enabled = true;
  clampWhenFinished = false;
  timeScale = 1;
  weight = 1;
  loopCount = 0;
  zeroSlopeAtStart = true;
  zeroSlopeAtEnd = true;

  /** @internal */
  _active = false;
  private _progress = 0;
  private _time = 0;
  private _lastBoundary = 0;
  private _finished = false;
  private _effectiveWeight = 1;
  private _fade: FadeState | null = null;
  private _bindingStates: TrackBindingState[] | null = null;

  constructor(mixer: AnimationMixer, clip: AnimationClip, root: Object3D) {
    this.mixer = mixer;
    this.clip = clip;
    this.root = root;
  }

  /** Current clip-local time in seconds. */
  get time(): number {
    return this._time;
  }

  set time(value: number) {
    const safe = Number.isFinite(value) ? value : 0;
    this._time = safe;
    this._progress = safe;
    const duration = this.clip.duration;
    this._lastBoundary = duration > 0 ? Math.floor(safe / duration) : 0;
  }

  getClip(): AnimationClip {
    return this.clip;
  }

  // --- lifecycle ---------------------------------------------------------

  /** Start/resume scheduling this action on its mixer. */
  play(): this {
    this.enabled = true;
    if (!this._active) this.mixer._activateAction(this);
    return this;
  }

  /** Stop and reset the action (back to time 0, weight restored later). */
  stop(): this {
    this.mixer._deactivateAction(this);
    this.reset();
    return this;
  }

  /** Rewind to time 0 and clear finished/fade state without unscheduling. */
  reset(): this {
    this.paused = false;
    this.enabled = true;
    this._time = 0;
    this._progress = 0;
    this._lastBoundary = 0;
    this.loopCount = 0;
    this._finished = false;
    this._fade = null;
    this._effectiveWeight = this.weight;
    return this;
  }

  /** Stop immediately (duration 0) or fade out over `duration` seconds. */
  halt(duration = 0): this {
    if (duration > 0) return this.fadeOut(duration);
    return this.stop();
  }

  // --- configuration -----------------------------------------------------

  setLoop(mode: LoopMode, repetitions = Infinity): this {
    this.loop = mode;
    this.repetitions = mode === LoopOnce ? 1 : repetitions;
    return this;
  }

  setWeight(weight: number): this {
    this.weight = weight;
    return this;
  }

  setEffectiveWeight(weight: number): this {
    this.weight = weight;
    this._effectiveWeight = this.enabled ? weight : 0;
    this._fade = null;
    return this;
  }

  getEffectiveWeight(): number {
    return this._effectiveWeight;
  }

  setEffectiveTimeScale(timeScale: number): this {
    this.timeScale = timeScale;
    return this;
  }

  getEffectiveTimeScale(): number {
    return this.timeScale;
  }

  isRunning(): boolean {
    return this.enabled && !this.paused && this.timeScale !== 0 && this._active;
  }

  isScheduled(): boolean {
    return this._active;
  }

  // --- fading ------------------------------------------------------------

  private currentFadeFactor(): number {
    const fade = this._fade;
    if (!fade) return 1;
    if (fade.duration <= 0) return fade.to;
    const progress = Math.max(
      0,
      Math.min(1, (this.mixer.time - fade.start) / fade.duration),
    );
    return fade.from + (fade.to - fade.from) * progress;
  }

  /** Fade the action in from weight 0 over `duration` seconds. */
  fadeIn(duration: number): this {
    this.enabled = true;
    const from = this._fade ? this.currentFadeFactor() : 0;
    this._fade = {
      start: this.mixer.time,
      duration: Math.max(0, duration),
      from,
      to: 1,
    };
    return this;
  }

  /** Fade the action out to weight 0 over `duration` seconds. */
  fadeOut(duration: number): this {
    const from = this._fade ? this.currentFadeFactor() : 1;
    this._fade = {
      start: this.mixer.time,
      duration: Math.max(0, duration),
      from,
      to: 0,
    };
    return this;
  }

  /** Cross-fade this action in while `fadeOutAction` fades out. */
  crossFadeFrom(fadeOutAction: AnimationAction, duration: number, _warp = false): this {
    fadeOutAction.fadeOut(duration);
    this.fadeIn(duration);
    return this;
  }

  /** Cross-fade `fadeInAction` in while this action fades out. */
  crossFadeTo(fadeInAction: AnimationAction, duration: number, warp = false): this {
    fadeInAction.crossFadeFrom(this, duration, warp);
    return this;
  }

  stopFading(): this {
    this._fade = null;
    return this;
  }

  stopWarping(): this {
    return this;
  }

  // --- sampling ----------------------------------------------------------

  /** @internal */
  _update(
    mixerTime: number,
    deltaTime: number,
    accumulators: Map<string, Accumulator>,
  ): void {
    const weight = this._updateWeight(mixerTime);
    if (weight <= 0) return;

    const duration = Math.max(0, this.clip.duration);
    let sampleTime = this._time;

    if (!this.paused) {
      sampleTime = this._advanceTime(deltaTime, duration);
    } else {
      sampleTime = Math.max(0, Math.min(duration, this._time));
    }

    this._ensureBindings();
    if (!this._bindingStates) return;
    for (const state of this._bindingStates) {
      if (!state.binding) continue;
      const values = new Array<number>(state.track.valueSize);
      state.track.sample(sampleTime, values);
      accumulate(accumulators, state.binding, values, weight);
    }
  }

  private _updateWeight(mixerTime: number): number {
    if (!this.enabled) {
      this._effectiveWeight = 0;
      return 0;
    }
    let factor = 1;
    const fade = this._fade;
    if (fade) {
      if (fade.duration <= 0) {
        factor = fade.to;
        this._fade = null;
      } else {
        const progress = Math.max(0, Math.min(1, (mixerTime - fade.start) / fade.duration));
        factor = fade.from + (fade.to - fade.from) * progress;
        if (progress >= 1) {
          factor = fade.to;
          this._fade = null;
        }
      }
      if (factor === 0 && fade.to === 0) this.enabled = false;
    }
    if (!this.enabled) {
      this._effectiveWeight = 0;
      return 0;
    }
    this._effectiveWeight = this.weight * factor;
    return this._effectiveWeight;
  }

  private _advanceTime(deltaTime: number, duration: number): number {
    if (duration <= 0) {
      this._time = 0;
      this._progress = 0;
      return 0;
    }

    const delta = deltaTime * this.timeScale;
    if (this.loop === LoopOnce) {
      this._progress += delta;
      let time = this._progress;
      let finishedDirection = 0;
      if (time >= duration) {
        time = duration;
        finishedDirection = 1;
      } else if (time < 0) {
        time = 0;
        finishedDirection = -1;
      }
      this._progress = time;
      this._time = time;
      if (finishedDirection !== 0 && !this._finished) {
        this._finish(finishedDirection);
      }
      return time;
    }

    // LoopRepeat / LoopPingPong: progress is unbounded; boundaries at every
    // `duration` seconds represent one completed loop segment.
    this._progress += delta;
    const boundary = Math.floor(this._progress / duration);
    const loopDelta = boundary - this._lastBoundary;

    if (loopDelta !== 0) {
      const crossings = Math.abs(loopDelta);
      const completed = this.loopCount + crossings;
      if (Number.isFinite(this.repetitions) && completed >= this.repetitions) {
        if (this._finished) {
          return this._time;
        }
        this.loopCount = this.repetitions;
        this._lastBoundary = boundary;
        this._finished = true;
        const direction = delta < 0 || (delta === 0 && loopDelta < 0) ? -1 : 1;
        let finalTime: number;
        if (this.loop === LoopPingPong) {
          finalTime = Math.abs(boundary) % 2 === 0 ? 0 : duration;
        } else {
          finalTime = direction > 0 ? duration : 0;
        }
        this._time = finalTime;
        this._progress = boundary * duration;
        this._finish(direction);
        return finalTime;
      }

      this.loopCount = completed;
      this._lastBoundary = boundary;
      this.mixer.dispatchEvent({
        type: 'loop',
        action: this,
        loopDelta,
      });
    }

    let sampleTime: number;
    if (this.loop === LoopPingPong) {
      const phase = euclideanModulo(this._progress, duration * 2);
      sampleTime = phase <= duration ? phase : duration * 2 - phase;
    } else {
      sampleTime = euclideanModulo(this._progress, duration);
    }
    this._time = sampleTime;
    return sampleTime;
  }

  private _finish(direction: number): void {
    this._finished = true;
    if (this.clampWhenFinished) this.paused = true;
    else this.enabled = false;
    this.mixer.dispatchEvent({
      type: 'finished',
      action: this,
      direction,
    });
  }

  private _ensureBindings(): void {
    if (!this._bindingStates) {
      this._bindingStates = this.clip.tracks.map((track) => ({ track, binding: null }));
    }
    for (const state of this._bindingStates) {
      if (!state.binding) {
        state.binding = resolveTrackBinding(this.root, state.track);
      }
    }
  }
}

// ---------------------------------------------------------------------------
// AnimationMixer
// ---------------------------------------------------------------------------

export interface AnimationMixerEvent {
  type: string;
  action?: AnimationAction;
  loopDelta?: number;
  direction?: number;
  [key: string]: unknown;
}

type MixerListener = (event: AnimationMixerEvent) => void;

/** Plays `AnimationAction`s for a root object (three.js `AnimationMixer`). */
export class AnimationMixer {
  readonly root: Object3D;
  time = 0;

  private readonly _actions: AnimationAction[] = [];
  private readonly _activeActions = new Set<AnimationAction>();
  private readonly _clips: AnimationClip[] = [];
  private readonly _roots: Object3D[] = [];
  private readonly _listeners = new Map<string, Set<MixerListener>>();
  private _disposed = false;

  constructor(root: Object3D) {
    this.root = root;
  }

  // --- action cache ------------------------------------------------------

  clipAction(clip: AnimationClip, optionalRoot?: Object3D, _blendMode?: number): AnimationAction {
    if (this._disposed) {
      throw new Error('AnimationMixer: disposed mixer cannot create actions');
    }
    const root = optionalRoot ?? this.root;
    const existing = this._actions.find((action) => action.clip === clip && action.root === root);
    if (existing) return existing;
    const action = new AnimationAction(this, clip, root);
    this._actions.push(action);
    if (!this._clips.includes(clip)) this._clips.push(clip);
    if (!this._roots.includes(root)) this._roots.push(root);
    return action;
  }

  existingAction(clip: AnimationClip, optionalRoot?: Object3D): AnimationAction | null {
    const root = optionalRoot ?? this.root;
    return this._actions.find((action) => action.clip === clip && action.root === root) ?? null;
  }

  /** @internal */
  _activateAction(action: AnimationAction): void {
    this._activeActions.add(action);
    action._active = true;
  }

  /** @internal */
  _deactivateAction(action: AnimationAction): void {
    this._activeActions.delete(action);
    action._active = false;
  }

  // --- playback ----------------------------------------------------------

  /** Advance every active action and write blended properties to the scene. */
  update(deltaTime: number): this {
    if (this._disposed) return this;
    const delta = Number.isFinite(deltaTime) ? deltaTime : 0;
    this.time += delta;
    if (this._activeActions.size === 0) return this;

    const accumulators = new Map<string, Accumulator>();
    for (const action of [...this._activeActions]) {
      action._update(this.time, delta, accumulators);
    }
    for (const accumulator of accumulators.values()) {
      applyAccumulator(accumulator);
    }
    return this;
  }

  stopAllAction(): this {
    for (const action of [...this._activeActions]) {
      action.stop();
    }
    return this;
  }

  // --- events ------------------------------------------------------------

  addEventListener(type: string, listener: MixerListener): this {
    let set = this._listeners.get(type);
    if (!set) {
      set = new Set();
      this._listeners.set(type, set);
    }
    set.add(listener);
    return this;
  }

  removeEventListener(type: string, listener: MixerListener): this {
    this._listeners.get(type)?.delete(listener);
    return this;
  }

  dispatchEvent(event: AnimationMixerEvent): this {
    const set = this._listeners.get(event.type);
    if (!set) return this;
    for (const listener of [...set]) listener(event);
    return this;
  }

  // --- cache management --------------------------------------------------

  uncacheAction(clip: AnimationClip, optionalRoot?: Object3D): void {
    const root = optionalRoot ?? this.root;
    const index = this._actions.findIndex(
      (action) => action.clip === clip && action.root === root,
    );
    if (index === -1) return;
    const [action] = this._actions.splice(index, 1);
    action.stop();
  }

  uncacheClip(clip: AnimationClip): void {
    for (let i = this._actions.length - 1; i >= 0; i -= 1) {
      if (this._actions[i].clip === clip) {
        const [action] = this._actions.splice(i, 1);
        action.stop();
      }
    }
    const clipIndex = this._clips.indexOf(clip);
    if (clipIndex !== -1) this._clips.splice(clipIndex, 1);
  }

  uncacheRoot(root: Object3D): void {
    for (let i = this._actions.length - 1; i >= 0; i -= 1) {
      if (this._actions[i].root === root) {
        const [action] = this._actions.splice(i, 1);
        action.stop();
      }
    }
    const rootIndex = this._roots.indexOf(root);
    if (rootIndex !== -1) this._roots.splice(rootIndex, 1);
  }

  /** Stop everything, drop all caches/listeners and reject future updates. */
  dispose(): void {
    if (this._disposed) return;
    this.stopAllAction();
    this._actions.length = 0;
    this._activeActions.clear();
    this._clips.length = 0;
    this._roots.length = 0;
    this._listeners.clear();
    this._disposed = true;
  }
}
