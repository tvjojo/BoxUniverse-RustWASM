import { describe, expect, it, vi } from 'vitest';
import {
  AnimationAction,
  AnimationClip,
  AnimationMixer,
  ColorKeyframeTrack,
  DirectionalLight,
  Euler,
  Group,
  InterpolateDiscrete,
  InterpolateLinear,
  InterpolateSmooth,
  KeyframeTrack,
  LoopOnce,
  LoopPingPong,
  LoopRepeat,
  Mesh,
  MeshStandardMaterial,
  NumberKeyframeTrack,
  Quaternion,
  QuaternionKeyframeTrack,
  Scene,
  Vector3,
  VectorKeyframeTrack,
} from '../src/compat';

function makeScene() {
  const scene = new Scene();
  const cube = new Mesh('box', new MeshStandardMaterial({
    color: [0.2, 0.4, 0.6],
    opacity: 0.9,
    roughness: 0.8,
  }));
  cube.name = 'cube';
  cube.position.set(1, 2, 3);
  scene.add(cube);
  const sun = new DirectionalLight(0xffffff, 1);
  sun.name = 'sun';
  sun.position.set(3, 5, 2);
  scene.add(sun);
  return { scene, cube, sun };
}

describe('compat keyframe tracks and clips', () => {
  it('samples scalar tracks with linear, discrete and smooth interpolation', () => {
    const times = [0, 1, 2];
    const values = [0, 10, 0];
    const linear = new NumberKeyframeTrack('cube.position.x', times, values);
    expect(linear.getValueSize()).toBe(1);
    expect(linear.getInterpolation()).toBe(InterpolateLinear);
    const out = [0];
    linear.sample(-1, out);
    expect(out[0]).toBe(0);
    linear.sample(0.5, out);
    expect(out[0]).toBeCloseTo(5, 5);
    linear.sample(1, out);
    expect(out[0]).toBeCloseTo(10, 5);
    linear.sample(1.5, out);
    expect(out[0]).toBeCloseTo(5, 5);
    linear.sample(9, out);
    expect(out[0]).toBe(0);

    const discrete = new NumberKeyframeTrack('cube.position.x', times, values, 'discrete');
    expect(discrete.getInterpolation()).toBe(InterpolateDiscrete);
    discrete.sample(0.99, out);
    expect(out[0]).toBeCloseTo(0, 5);
    discrete.sample(1.01, out);
    expect(out[0]).toBeCloseTo(10, 5);

    const smooth = new NumberKeyframeTrack('cube.position.x', times, values, InterpolateSmooth);
    smooth.sample(0.25, out);
    // smoothstep(0.25) = 0.25² * (3 - 0.5) = 0.15625
    expect(out[0]).toBeCloseTo(1.5625, 5);
    smooth.sample(0.5, out);
    expect(out[0]).toBeCloseTo(5, 5);
    expect(smooth.setInterpolation('linear').getInterpolation()).toBe(InterpolateLinear);
    expect(smooth.setInterpolation(99).getInterpolation()).toBe(InterpolateLinear);
  });

  it('samples vector, quaternion and colour tracks', () => {
    const vector = new VectorKeyframeTrack(
      'cube.position',
      [0, 1],
      [0, 0, 0, 4, 2, 6],
    );
    expect(vector.getValueSize()).toBe(3);
    const out3 = [0, 0, 0];
    vector.sample(0.25, out3);
    expect(out3.map((value) => Number(value.toFixed(5)))).toEqual([1, 0.5, 1.5]);

    const quaternion = new QuaternionKeyframeTrack(
      'cube.quaternion',
      [0, 1],
      [0, 0, 0, 1, 0, Math.sin(Math.PI / 4), 0, Math.cos(Math.PI / 4)],
    );
    const out4 = [0, 0, 0, 1];
    quaternion.sample(0.5, out4);
    expect(out4[0]).toBeCloseTo(0, 5);
    expect(out4[1]).toBeCloseTo(Math.sin(Math.PI / 8), 5);
    expect(out4[2]).toBeCloseTo(0, 5);
    expect(out4[3]).toBeCloseTo(Math.cos(Math.PI / 8), 5);
    const discreteQuat = new QuaternionKeyframeTrack(
      'cube.quaternion',
      [0, 1],
      [0, 0, 0, 1, 0, Math.sin(Math.PI / 4), 0, Math.cos(Math.PI / 4)],
      InterpolateDiscrete,
    );
    discreteQuat.sample(0.75, out4);
    expect(out4).toEqual([0, 0, 0, 1]);

    const color = new ColorKeyframeTrack(
      'cube.material.color',
      [0, 2],
      [0, 0, 0, 1, 0.5, 0.25],
    );
    expect(color.getValueSize()).toBe(3);
    color.sample(1, out3);
    expect(out3.map((value) => Number(value.toFixed(5)))).toEqual([0.5, 0.25, 0.125]);
  });

  it('rejects malformed tracks and clones tracks/clips', () => {
    expect(() => new KeyframeTrack('', [0], [0])).toThrow(/name/);
    expect(() => new KeyframeTrack('a.b', [], [])).toThrow(/times/);
    expect(() => new KeyframeTrack('a.b', [0, 1], [1, 2, 3], InterpolateLinear, 2)).toThrow(/multiple/);
    expect(() => new NumberKeyframeTrack('a.b', [0, 1], [1])).toThrow(/fewer values/);
    expect(() => new NumberKeyframeTrack('a.b', [0, 2, 1], [0, 1, 2])).toThrow(/sorted/);
    expect(() => new KeyframeTrack('a.b', [0], [0], InterpolateLinear, 0)).toThrow(/valueSize/);

    const source = new NumberKeyframeTrack('a.x', [0, 1], [1, 2], 'smooth');
    const copy = source.clone();
    expect(copy).toBeInstanceOf(NumberKeyframeTrack);
    expect(copy.name).toBe('a.x');
    expect(Array.from(copy.times)).toEqual([0, 1]);
    expect(Array.from(copy.values)).toEqual([1, 2]);
    expect(copy.getInterpolation()).toBe(InterpolateSmooth);
    // Mutating the clone must not change the source.
    copy.values[0] = 99;
    expect(source.values[0]).toBe(1);

    expect(new VectorKeyframeTrack('a.p', [0], [1, 2, 3]).clone()).toBeInstanceOf(VectorKeyframeTrack);
    expect(new QuaternionKeyframeTrack('a.q', [0], [0, 0, 0, 1]).clone()).toBeInstanceOf(QuaternionKeyframeTrack);
    expect(new ColorKeyframeTrack('a.c', [0], [1, 1, 1]).clone()).toBeInstanceOf(ColorKeyframeTrack);

    const vector = new VectorKeyframeTrack('cube.position', [0, 1], [0, 0, 0, 4, 2, 6]);
    const quaternion = new QuaternionKeyframeTrack(
      'cube.quaternion',
      [0, 1],
      [0, 0, 0, 1, 0, Math.sin(Math.PI / 4), 0, Math.cos(Math.PI / 4)],
    );
    const clip = new AnimationClip('move', -1, [vector, quaternion]);
    expect(clip.name).toBe('move');
    expect(clip.duration).toBe(1);
    expect(clip.uuid).toMatch(/^[0-9a-f-]{36}$/);
    expect(clip.resetDuration().duration).toBe(1);

    const timed = new AnimationClip('long', 5, [vector]);
    expect(timed.duration).toBe(5);
    timed.tracks.push(new NumberKeyframeTrack('a.b', [0, 9], [0, 1]));
    expect(timed.resetDuration().duration).toBe(9);
    const clipCopy = clip.clone();
    expect(clipCopy.tracks).toHaveLength(2);
    expect(clipCopy.tracks[0]).not.toBe(vector);
    expect(clipCopy.duration).toBe(1);
    expect(new AnimationClip('empty').duration).toBe(0);
    clipCopy.dispose();
    expect(clipCopy.tracks).toEqual([]);
    clipCopy.dispose();

    // Empty values are allowed only when there are no keyframes, which is already rejected;
    // an extra value frame beyond the times is accepted and ignored at the end.
    const extra = new NumberKeyframeTrack('a.b', [0], [3, 4]);
    const out = [0];
    extra.sample(10, out);
    expect(out[0]).toBe(3);
  });
});

describe('compat AnimationMixer bindings', () => {
  it('animates object transforms, material properties and light intensity', () => {
    const { scene, cube, sun } = makeScene();
    const clip = new AnimationClip('all', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [1, 2, 3, 5, 6, 7]),
      new VectorKeyframeTrack('cube.scale', [0, 1], [1, 1, 1, 2, 3, 4]),
      new VectorKeyframeTrack('cube.rotation', [0, 1], [0, 0, 0, 0, Math.PI / 2, 0]),
      new ColorKeyframeTrack('cube.material.color', [0, 1], [0.2, 0.4, 0.6, 1, 0, 0]),
      new NumberKeyframeTrack('cube.material.opacity', [0, 1], [0.9, 0.1]),
      new NumberKeyframeTrack('cube.material.roughness', [0, 1], [0.8, 0.2]),
      new NumberKeyframeTrack('sun.intensity', [0, 1], [1, 4]),
      new ColorKeyframeTrack('sun.color', [0, 1], [1, 1, 1, 1, 0.5, 0]),
    ]);
    const mixer = new AnimationMixer(scene);
    const action = mixer.clipAction(clip);
    expect(action).toBeInstanceOf(AnimationAction);
    expect(action.clip).toBe(clip);
    expect(action.root).toBe(scene);
    expect(action.loop).toBe(LoopRepeat);
    expect(action.repetitions).toBe(Infinity);
    expect(action.weight).toBe(1);
    expect(action.enabled).toBe(true);
    expect(action.getEffectiveWeight()).toBe(1);
    expect(action.isScheduled()).toBe(false);
    action.setLoop(LoopOnce);
    action.play();
    expect(action.isScheduled()).toBe(true);
    expect(action.isRunning()).toBe(true);

    mixer.update(0);
    expect(cube.position.toArray()).toEqual([1, 2, 3]);
    expect(cube.material.color.toArray().map((v) => Number(v.toFixed(5)))).toEqual([0.2, 0.4, 0.6]);

    mixer.update(0.5);
    expect(cube.position.x).toBeCloseTo(3, 5);
    expect(cube.position.y).toBeCloseTo(4, 5);
    expect(cube.position.z).toBeCloseTo(5, 5);
    expect(cube.scale.x).toBeCloseTo(1.5, 5);
    expect(cube.scale.y).toBeCloseTo(2, 5);
    expect(cube.scale.z).toBeCloseTo(2.5, 5);
    expect(new Euler().setFromQuaternion(cube.quaternion, 'YXZ').y).toBeCloseTo(Math.PI / 4, 5);
    expect(cube.rotation.y).toBeCloseTo(Math.PI / 4, 5);
    expect(cube.material.color.r).toBeCloseTo(0.6, 5);
    expect(cube.material.color.g).toBeCloseTo(0.2, 5);
    expect(cube.material.opacity).toBeCloseTo(0.5, 5);
    expect(cube.material.roughness).toBeCloseTo(0.5, 5);
    expect(sun.intensity).toBeCloseTo(2.5, 5);
    expect(sun.color.g).toBeCloseTo(0.75, 5);
    expect(mixer.time).toBeCloseTo(0.5, 6);

    mixer.update(0.5);
    expect(cube.position.toArray().map((v) => Number(v.toFixed(5)))).toEqual([5, 6, 7]);
    expect(cube.material.opacity).toBeCloseTo(0.1, 5);
    expect(sun.intensity).toBeCloseTo(4, 5);
    mixer.dispose();
  });

  it('binds component and nested scalar/colour paths', () => {
    const { scene, cube, sun } = makeScene();
    const clip = new AnimationClip('components', 1, [
      new NumberKeyframeTrack('cube.position[y]', [0, 1], [2, 10]),
      new NumberKeyframeTrack('cube.material.color.r', [0, 1], [0.2, 0.8]),
      new NumberKeyframeTrack('sun.color[b]', [0, 1], [1, 0]),
      new NumberKeyframeTrack('cube.rotation.x', [0, 1], [0, 1]),
      new VectorKeyframeTrack('cube.scale', [0, 1], [1, 1, 1, 2, 2, 2]),
    ]);
    const mixer = new AnimationMixer(scene);
    const action = mixer.clipAction(clip).play();
    mixer.update(0.5);
    expect(cube.position.x).toBe(1);
    expect(cube.position.y).toBeCloseTo(6, 5);
    expect(cube.position.z).toBe(3);
    expect(cube.material.color.r).toBeCloseTo(0.5, 5);
    expect(cube.material.color.g).toBeCloseTo(0.4, 5);
    expect(sun.color.b).toBe(0.5);
    expect(cube.rotation.x).toBeCloseTo(0.5, 5);
    expect(cube.quaternion.x).toBeCloseTo(Math.sin(0.25), 5);
    expect(cube.scale.x).toBeCloseTo(1.5, 5);

    // Full-component tracks (e.g. VectorKeyframeTrack + rotation) are unaffected.
    const quatClip = new AnimationClip('quat', 1, [
      new QuaternionKeyframeTrack(
        'cube.quaternion',
        [0, 1],
        [0, 0, 0, 1, 0, Math.sin(Math.PI / 4), 0, Math.cos(Math.PI / 4)],
      ),
    ]);
    const quatAction = mixer.clipAction(quatClip).play();
    action.stop();
    mixer.update(0.5);
    expect(quatAction.time).toBeGreaterThan(0);
    const expected = new Quaternion(0, Math.sin(Math.PI / 8), 0, Math.cos(Math.PI / 8));
    expect(cube.quaternion.equals(expected, 1e-5)).toBe(true);
    expect(cube.rotation.y).toBeCloseTo(Math.PI / 4, 5);
    mixer.dispose();
  });

  it('ignores malformed or unresolved tracks and resolves late-added nodes', () => {
    const { scene, cube } = makeScene();
    const clip = new AnimationClip('mixed', 1, [
      new NumberKeyframeTrack('missing.position[x]', [0, 1], [0, 1]),
      new NumberKeyframeTrack('cube.material.missing', [0, 1], [0, 1]),
      new VectorKeyframeTrack('cube.position', [0, 1], [1, 2, 3, 8, 9, 10]),
      new KeyframeTrack('bad-name', [0, 1], [0, 1]),
      new NumberKeyframeTrack('cube.position[9]', [0, 1], [0, 1]),
      new NumberKeyframeTrack('cube.material.color.z', [0, 1], [0, 1]),
    ]);
    const mixer = new AnimationMixer(scene);
    const action = mixer.clipAction(clip).play();
    expect(() => mixer.update(0.5)).not.toThrow();
    expect(cube.position.x).toBeCloseTo(4.5, 5);
    expect(cube.position.y).toBeCloseTo(5.5, 5);
    expect(cube.position.z).toBeCloseTo(6.5, 5);

    // Track for a node that is added later starts applying once it exists.
    const lateClip = new AnimationClip('late', 1, [
      new NumberKeyframeTrack('late-box.position[x]', [0, 1], [0, 10]),
    ]);
    const lateAction = mixer.clipAction(lateClip).play();
    mixer.update(0);
    const lateBox = new Mesh('box', new MeshStandardMaterial());
    lateBox.name = 'late-box';
    scene.add(lateBox);
    mixer.update(0.5);
    expect(lateAction.isRunning()).toBe(true);
    expect(lateBox.position.x).toBeCloseTo(5, 5);

    // Track bound to a non-numeric target is ignored.
    const badClip = new AnimationClip('bad', 1, [
      new NumberKeyframeTrack('late-box.visible', [0, 1], [0, 1]),
      new VectorKeyframeTrack('late-box.material', [0, 1], [1, 2, 3, 4, 5, 6]),
    ]);
    const beforePosition = lateBox.position.clone();
    mixer.clipAction(badClip).play();
    mixer.update(0.25);
    expect(lateBox.position.x).toBeCloseTo(7.5, 5);

    action.stop();
    lateAction.stop();
    expect(lateBox.position.x).toBeCloseTo(7.5, 5);
    const afterStop = lateBox.position.clone();
    mixer.update(1);
    expect(lateBox.position.equals(afterStop)).toBe(true);
    mixer.uncacheAction(lateClip);
    mixer.dispose();
  });

  it('supports optional subtrees and cancelling/replacing cached actions', () => {
    const { scene, cube } = makeScene();
    const rig = new Group();
    rig.name = 'rig';
    const child = new Mesh('box', new MeshStandardMaterial());
    child.name = 'arm';
    rig.add(child);
    scene.add(rig);

    const clip = new AnimationClip('arm', 1, [
      new VectorKeyframeTrack('arm.position', [0, 1], [0, 0, 0, 0, 2, 0]),
    ]);
    const mixer = new AnimationMixer(scene);
    const subtreeAction = mixer.clipAction(clip, rig);
    expect(subtreeAction.root).toBe(rig);
    expect(mixer.clipAction(clip, rig)).toBe(subtreeAction);
    expect(mixer.existingAction(clip, rig)).toBe(subtreeAction);
    expect(mixer.existingAction(clip)).toBeNull();
    const rootAction = mixer.clipAction(clip);
    expect(rootAction).not.toBe(subtreeAction);
    subtreeAction.play();
    rootAction.play();
    mixer.update(0.5);
    expect(child.position.y).toBeCloseTo(1, 5);

    // Both actions write the same property; weights accumulate to an average.
    const extra = new AnimationClip('arm-high', 1, [
      new VectorKeyframeTrack('arm.position', [0, 1], [0, 10, 0, 0, 10, 0]),
    ]);
    const extraAction = mixer.clipAction(extra).play();
    mixer.update(0);
    // Position now gets 1.0 from the two c1 actions plus ~1.0 from extra → average ≈ 4.
    expect(child.position.y).toBeCloseTo(4, 1);
    extraAction.stop();
    mixer.uncacheAction(clip, rig);
    expect(mixer.existingAction(clip, rig)).toBeNull();
    mixer.uncacheClip(extra);
    expect(mixer.existingAction(extra)).toBeNull();
    mixer.uncacheRoot(scene);
    expect(mixer.existingAction(clip)).toBeNull();
    expect(cube.position.toArray()).toEqual([1, 2, 3]);
    mixer.dispose();
  });
});

describe('compat AnimationAction looping, events and keys', () => {
  it('loops with LoopRepeat, emits loop/finished events and honours repetitions/clamp', () => {
    const { scene, cube } = makeScene();
    const clip = new AnimationClip('slide', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [1, 2, 3, 11, 2, 3]),
    ]);
    const mixer = new AnimationMixer(scene);
    const loops: Array<{ action: AnimationAction; loopDelta?: number }> = [];
    const finished: Array<{ action: AnimationAction; direction?: number }> = [];
    const onLoop = (event: { action?: AnimationAction; loopDelta?: number }) => {
      loops.push({ action: event.action as AnimationAction, loopDelta: event.loopDelta });
    };
    const onFinished = (event: { action?: AnimationAction; direction?: number }) => {
      finished.push({ action: event.action as AnimationAction, direction: event.direction });
    };
    mixer.addEventListener('loop', onLoop);
    mixer.addEventListener('finished', onFinished);

    const action = mixer.clipAction(clip).play();
    mixer.update(0.25);
    expect(loops).toHaveLength(0);
    expect(cube.position.x).toBeCloseTo(3.5, 5);
    mixer.update(0.25);
    expect(cube.position.x).toBeCloseTo(6, 5);
    mixer.update(0.75); // progress = 1.25 → one loop, wraps to 0.25
    expect(loops).toHaveLength(1);
    expect(loops[0].action).toBe(action);
    expect(loops[0].loopDelta).toBe(1);
    expect(action.loopCount).toBe(1);
    expect(action.time).toBeCloseTo(0.25, 5);
    expect(cube.position.x).toBeCloseTo(3.5, 5);
    mixer.update(2); // progress = 3.25 → crosses two boundaries at once
    expect(loops).toHaveLength(2);
    expect(loops[1].loopDelta).toBe(2);
    expect(action.loopCount).toBe(3);
    expect(action.time).toBeCloseTo(0.25, 5);

    // Replacing the loop settings: finite repetitions finish at the clip end.
    action.reset();
    action.setLoop(LoopRepeat, 2);
    expect(action.loop).toBe(LoopRepeat);
    expect(action.repetitions).toBe(2);
    mixer.update(0.5);
    expect(finished).toHaveLength(0);
    mixer.update(0.5); // progress 1 → first loop completed (loopCount 1 < 2)
    expect(loops).toHaveLength(3);
    expect(action.loopCount).toBe(1);
    mixer.update(1); // progress 2 → repetitions reached
    expect(finished).toHaveLength(1);
    expect(finished[0].action).toBe(action);
    expect(finished[0].direction).toBe(1);
    expect(action.enabled).toBe(false);
    expect(action.loopCount).toBe(2);
    expect(action.time).toBeCloseTo(1, 5);
    expect(cube.position.x).toBeCloseTo(11, 5);
    mixer.update(1);
    expect(finished).toHaveLength(1);
    expect(action.isRunning()).toBe(false);

    // clampWhenFinished pauses on the last frame without disabling the action.
    action.reset();
    action.clampWhenFinished = true;
    action.play();
    mixer.update(2.5);
    expect(finished).toHaveLength(2);
    expect(action.paused).toBe(true);
    expect(action.enabled).toBe(true);
    expect(cube.position.x).toBeCloseTo(11, 5);
    mixer.update(1);
    expect(finished).toHaveLength(2);
    expect(cube.position.x).toBeCloseTo(11, 5);

    mixer.removeEventListener('loop', onLoop);
    mixer.removeEventListener('finished', onFinished);
    action.reset().setLoop(LoopRepeat, Infinity).play();
    mixer.update(1.25);
    expect(loops).toHaveLength(3); // listener removed → no new entries
    expect(finished).toHaveLength(2);
    mixer.dispose();
  });

  it('plays LoopOnce forward and backward with finished events and reset/play', () => {
    const { scene, cube } = makeScene();
    const clip = new AnimationClip('once', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [0, 0, 0, 10, 0, 0]),
    ]);
    const mixer = new AnimationMixer(scene);
    const onFinished = vi.fn();
    mixer.addEventListener('finished', onFinished);

    const action = mixer.clipAction(clip).setLoop(LoopOnce);
    expect(action.loop).toBe(LoopOnce);
    expect(action.repetitions).toBe(1);
    expect(action.clampWhenFinished).toBe(false);
    action.play();
    mixer.update(0.4);
    expect(onFinished).not.toHaveBeenCalled();
    expect(cube.position.x).toBeCloseTo(4, 5);
    expect(action.isRunning()).toBe(true);
    mixer.update(0.7);
    expect(onFinished).toHaveBeenCalledTimes(1);
    expect(onFinished.mock.calls[0][0].direction).toBe(1);
    expect(action.enabled).toBe(false);
    expect(action.isRunning()).toBe(false);
    expect(cube.position.x).toBeCloseTo(10, 5);
    expect(action.time).toBeCloseTo(1, 5);
    mixer.update(1);
    expect(onFinished).toHaveBeenCalledTimes(1);

    // reset() rewinds and re-enables; play() schedules again.
    action.reset();
    expect(action.time).toBe(0);
    expect(action.enabled).toBe(true);
    action.play();
    mixer.update(0.5);
    expect(cube.position.x).toBeCloseTo(5, 5);

    // clampWhenFinished retains the last pose and does not re-emit.
    action.stop();
    action.clampWhenFinished = true;
    action.play();
    mixer.update(0.6);
    expect(cube.position.x).toBeCloseTo(6, 5);
    expect(onFinished).toHaveBeenCalledTimes(1);
    mixer.update(0.6);
    expect(cube.position.x).toBeCloseTo(10, 5);
    expect(onFinished).toHaveBeenCalledTimes(2);
    expect(action.paused).toBe(true);
    mixer.update(1);
    expect(onFinished).toHaveBeenCalledTimes(2);
    expect(action.time).toBeCloseTo(1, 5);
    expect(cube.position.x).toBeCloseTo(10, 5);

    // Reverse playback from the end reaches time 0 and finishes with direction -1.
    action.stop();
    action.clampWhenFinished = false;
    action.setEffectiveTimeScale(-1);
    expect(action.getEffectiveTimeScale()).toBe(-1);
    action.time = 1;
    action.play();
    mixer.update(0.4);
    expect(cube.position.x).toBeCloseTo(6, 5);
    expect(action.time).toBeCloseTo(0.6, 5);
    mixer.update(0.7);
    expect(onFinished).toHaveBeenCalledTimes(3);
    expect(onFinished.mock.calls[2][0].direction).toBe(-1);
    expect(action.enabled).toBe(false);
    expect(action.time).toBe(0);
    expect(cube.position.x).toBeCloseTo(0, 5);
    mixer.dispose();
  });

  it('ping-pongs between forward and backward playback', () => {
    const { scene, cube } = makeScene();
    const clip = new AnimationClip('ping', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [0, 0, 0, 10, 0, 0]),
    ]);
    const mixer = new AnimationMixer(scene);
    const events: Array<{ type: string; loopDelta?: number; direction?: number }> = [];
    mixer.addEventListener('loop', (e) => events.push({ type: e.type, loopDelta: e.loopDelta }));
    mixer.addEventListener('finished', (e) => events.push({ type: e.type, direction: e.direction }));
    const action = mixer.clipAction(clip).setLoop(LoopPingPong).play();

    mixer.update(0.25);
    expect(cube.position.x).toBeCloseTo(2.5, 5);
    mixer.update(0.5); // raw 0.75 → forward still
    expect(cube.position.x).toBeCloseTo(7.5, 5);
    mixer.update(0.5); // raw 1.25 → boundary 1, reflecting: time 0.75
    expect(cube.position.x).toBeCloseTo(7.5, 5);
    expect(action.time).toBeCloseTo(0.75, 5);
    expect(events).toEqual([{ type: 'loop', loopDelta: 1 }]);
    expect(action.loopCount).toBe(1);

    mixer.update(0.5); // raw 1.75 → reflected 0.25
    expect(action.time).toBeCloseTo(0.25, 5);
    expect(cube.position.x).toBeCloseTo(2.5, 5);

    mixer.update(0.5); // raw 2.25 → boundary 2, looping back to forward
    expect(action.time).toBeCloseTo(0.25, 5);
    expect(cube.position.x).toBeCloseTo(2.5, 5);
    expect(action.loopCount).toBe(2);
    expect(events).toHaveLength(2);

    // Two repetitions: forward + backward, finishing at the reflected start.
    action.reset();
    action.setLoop(LoopPingPong, 2);
    action.play();
    mixer.update(1.25);
    expect(events).toHaveLength(3);
    events.length = 0;
    mixer.update(1); // raw 2.25 crosses boundary 2 → finish
    expect(events).toEqual([{ type: 'finished', direction: 1 }]);
    expect(action.enabled).toBe(false);
    expect(action.loopCount).toBe(2);
    expect(action.time).toBe(0);
    expect(cube.position.x).toBeCloseTo(0, 5);
    mixer.dispose();
  });

  it('weights, fades and cross-fades blend two actions', () => {
    const { scene, cube } = makeScene();
    const clipA = new AnimationClip('A', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [0, 0, 0, 10, 0, 0]),
    ]);
    const clipB = new AnimationClip('B', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [100, 0, 0, 110, 0, 0]),
    ]);
    const mixer = new AnimationMixer(scene);
    const actionA = mixer.clipAction(clipA).setLoop(LoopOnce);
    const actionB = mixer.clipAction(clipB).setLoop(LoopOnce);
    actionA.clampWhenFinished = true;
    actionB.clampWhenFinished = true;

    // Single action with weight 0.25 blends 25% animation with 75% original (x=1).
    actionA.play();
    actionA.weight = 0.25;
    mixer.update(0);
    expect(cube.position.x).toBeCloseTo(1 * 0.75 + 0 * 0.25, 5);
    mixer.update(0.5);
    expect(cube.position.x).toBeCloseTo(1 * 0.75 + 5 * 0.25, 5);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(0.25, 6);

    // Two actions with weights summing to 1 cross-blend by weighted average.
    actionA.setWeight(0.5);
    actionB.setWeight(0.5).play();
    mixer.update(0);
    // A is at 0.5s (x=5), B has just started at 0s (x=100) → average 52.5.
    expect(cube.position.x).toBeCloseTo(52.5, 5);
    actionA.setWeight(1);
    actionB.setWeight(1);
    mixer.update(0);
    // Total weight 2 > 1 normalises: (5 + 100) / 2 = 52.5.
    expect(cube.position.x).toBeCloseTo(52.5, 5);

    // setEffectiveWeight resets the base weight and cancels fades.
    actionB.stop();
    actionA.setEffectiveWeight(1);
    actionA.reset().play();
    mixer.update(0.25);
    expect(cube.position.x).toBeCloseTo(2.5, 5);

    // Fade in over 1 second from original pose.
    actionA.reset().fadeIn(1).play();
    mixer.update(0.25);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(0.25, 5);
    expect(cube.position.x).toBeCloseTo(1 * 0.75 + 2.5 * 0.25, 5);
    mixer.update(0.25); // mixer time advanced by 0.5 total since fade start
    expect(actionA.getEffectiveWeight()).toBeCloseTo(0.5, 5);
    mixer.update(0.5);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(1, 5);
    expect(cube.position.x).toBeCloseTo(10, 5);

    // Fade out blends back towards the original pose and disables the action.
    actionA.fadeOut(1);
    mixer.update(0.5);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(0.5, 5);
    expect(actionA.enabled).toBe(true);
    mixer.update(0.6);
    expect(actionA.getEffectiveWeight()).toBe(0);
    expect(actionA.enabled).toBe(false);
    expect(actionA.isRunning()).toBe(false);
    mixer.update(1);
    expect(actionA.getEffectiveWeight()).toBe(0);

    // Cross-fade B over A.
    actionA.stop();
    actionA.reset().play();
    actionB.reset().play();
    actionA.weight = 1;
    actionB.weight = 1;
    mixer.update(0); // resolve bindings at current time
    const fadeStart = mixer.time;
    actionB.crossFadeFrom(actionA, 1);
    mixer.update(0.5);
    expect(mixer.time - fadeStart).toBeCloseTo(0.5, 5);
    expect(actionA.enabled).toBe(true);
    expect(actionB.enabled).toBe(true);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(0.5, 5);
    expect(actionB.getEffectiveWeight()).toBeCloseTo(0.5, 5);
    // Both sample time 0.5: A=5, B=105, weights 0.5/0.5 → average 55.
    expect(cube.position.x).toBeCloseTo(55, 5);
    mixer.update(0.6);
    expect(actionA.enabled).toBe(false);
    expect(actionB.enabled).toBe(true);
    expect(actionB.getEffectiveWeight()).toBeCloseTo(1, 5);
    // B now drives position alone and clamps on its final keyframe.
    expect(cube.position.x).toBeCloseTo(110, 5);

    // crossFadeTo is symmetric and stopFading cancels a fade.
    actionA.stop();
    actionA.reset().play();
    actionB.stop();
    actionB.reset().play();
    actionB.crossFadeTo(actionA, 1);
    expect(actionA.enabled).toBe(true);
    mixer.update(0.5);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(0.5, 5);
    expect(actionB.getEffectiveWeight()).toBeCloseTo(0.5, 5);
    actionA.stopFading();
    mixer.update(0);
    expect(actionA.getEffectiveWeight()).toBeCloseTo(1, 5);

    // halt(0) stops immediately; halt(duration) fades out.
    actionB.halt(0);
    expect(actionB.isScheduled()).toBe(false);
    actionA.halt(0.5);
    mixer.update(0.25);
    expect(actionA.enabled).toBe(true);
    mixer.update(0.3);
    expect(actionA.enabled).toBe(false);

    // stopWarping is a no-op that keeps chaining.
    expect(actionA.stopWarping()).toBe(actionA);
    mixer.dispose();
  });

  it('handles pause, disabled, timeScale 0, mixer lifecycle and dispose guards', () => {
    const { scene, cube } = makeScene();
    const clip = new AnimationClip('life', 1, [
      new VectorKeyframeTrack('cube.position', [0, 1], [1, 2, 3, 9, 2, 3]),
    ]);
    const mixer = new AnimationMixer(scene);
    expect(mixer.root).toBe(scene);
    const action = mixer.clipAction(clip);
    expect(mixer.clipAction(clip)).toBe(action);
    expect(mixer.existingAction(clip)).toBe(action);

    // Not scheduled until play(): update does nothing.
    mixer.update(0.5);
    expect(cube.position.x).toBe(1);
    expect(action.time).toBe(0);

    action.paused = true;
    action.play();
    expect(action.isRunning()).toBe(false);
    expect(action.isScheduled()).toBe(true);
    mixer.update(0.5);
    expect(action.time).toBe(0);
    expect(cube.position.x).toBe(1);

    action.paused = false;
    action.play();
    mixer.update(0.5);
    expect(action.time).toBeCloseTo(0.5, 5);
    expect(cube.position.x).toBeCloseTo(5, 5);
    expect(action.isRunning()).toBe(true);
    action.paused = true;
    mixer.update(1);
    expect(action.time).toBeCloseTo(0.5, 5);
    expect(cube.position.x).toBeCloseTo(5, 5);
    action.paused = false;

    action.setEffectiveTimeScale(0);
    expect(action.isRunning()).toBe(false);
    mixer.update(0.5);
    expect(action.time).toBeCloseTo(0.5, 5);
    action.setEffectiveTimeScale(1);

    // Updating with non-finite deltas is ignored.
    mixer.update(Number.NaN);
    expect(action.time).toBeCloseTo(0.5, 5);

    // stop() unschedules and resets.
    action.stop();
    expect(action.isScheduled()).toBe(false);
    expect(action.isRunning()).toBe(false);
    expect(action.time).toBe(0);
    expect(action.loopCount).toBe(0);
    const frozen = cube.position.clone();
    mixer.update(1);
    expect(cube.position.equals(frozen)).toBe(true);

    // stopAllAction stops every active action.
    const action2 = mixer.clipAction(new AnimationClip('other', 1, [
      new NumberKeyframeTrack('cube.position[y]', [0, 1], [2, 4]),
    ])).play();
    action.reset().play();
    mixer.stopAllAction();
    expect(action.isScheduled()).toBe(false);
    expect(action2.isScheduled()).toBe(false);

    // Explicit time assignment samples directly on the next update.
    action.time = 0.25;
    action.play();
    mixer.update(0);
    expect(cube.position.x).toBeCloseTo(3, 5);

    // Uncache removes and stops; creating it again returns a fresh action.
    mixer.uncacheAction(clip);
    expect(mixer.existingAction(clip)).toBeNull();
    expect(action.isScheduled()).toBe(false);
    const recreated = mixer.clipAction(clip);
    expect(recreated).not.toBe(action);

    // dispose stops everything and rejects new actions; second dispose is safe.
    recreated.play();
    mixer.dispose();
    expect(recreated.isScheduled()).toBe(false);
    mixer.dispose();
    expect(() => mixer.clipAction(clip)).toThrow(/disposed/);
    const before = cube.position.clone();
    mixer.update(1);
    expect(cube.position.equals(before)).toBe(true);
  });
});
