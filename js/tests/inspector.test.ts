import { describe, expect, it } from 'vitest';
import {
  collectInspector,
  formatBytes,
  formatInspectorLines,
} from '../src/inspector';
import type { InspectorEngine } from '../src/inspector';

function fullEngine(): InspectorEngine {
  return {
    renderer_name: () => 'WebGL2 test',
    fps: () => 59.94,
    last_draw_ms: () => 0.42,
    scene_stats: () => [21, 3, 64],
    state_stats: () => [5, 21, 3, 24, 1, 0],
    memory_stats: () => [4_500_000, 72, 1, 64, 2, 3, 7, 30],
    object_count: () => 72,
    instance_group_count: () => 1,
    transparent_draws: () => 1,
    shader_program_count: () => 2,
    texture_count: () => 3,
    gpu_timer_supported: () => true,
    gpu_frame_time_ms: () => 0.8,
    quality_preset: () => 'balanced',
  };
}

describe('inspector snapshot', () => {
  it('maps every engine diagnostic onto the snapshot', () => {
    const snapshot = collectInspector(fullEngine());
    expect(snapshot).toMatchObject({
      renderer: 'WebGL2 test',
      fps: 59.94,
      frameMs: 0.42,
      drawCalls: 21,
      culled: 3,
      instances: 64,
      objects: 72,
      groups: 1,
      transparent: 1,
      programs: 2,
      textures: 3,
      programSwitches: 5,
      meshSwitches: 21,
      textureBinds: 3,
      triangleSorts: 1,
      triangleSortSkips: 0,
      heapBytes: 4_500_000,
      instanceCapacity: 64,
      lodLevels: 2,
      uploadedMeshes: 7,
      gpuSupported: true,
      gpuMs: 0.8,
      quality: 'balanced',
    });
  });

  it('falls back to zeros and n/a when the engine exposes nothing', () => {
    const snapshot = collectInspector({});
    expect(snapshot.renderer).toBe('unknown');
    expect(snapshot.drawCalls).toBe(0);
    expect(snapshot.objects).toBe(0);
    expect(snapshot.gpuSupported).toBe(false);
    expect(snapshot.gpuMs).toBe(-1);
    expect(snapshot.quality).toBe('default');
    const text = formatInspectorLines(snapshot).join('\n');
    expect(text).toContain('n/a');
  });

  it('survives throwing or short diagnostics arrays', () => {
    const engine: InspectorEngine = {
      renderer_name: () => {
        throw new Error('renderer not initialized');
      },
      scene_stats: () => [4],
      state_stats: () => [],
      memory_stats: () => [1_000_000],
      object_count: () => Number.NaN,
      texture_count: () => 0,
      gpu_timer_supported: () => true,
      gpu_frame_time_ms: () => -1,
    };
    const snapshot = collectInspector(engine);
    expect(snapshot.renderer).toBe('unknown');
    expect(snapshot.drawCalls).toBe(4);
    expect(snapshot.culled).toBe(0);
    expect(snapshot.objects).toBe(0);
    expect(snapshot.textures).toBe(0);
    expect(snapshot.gpuSupported).toBe(true);
    expect(snapshot.gpuMs).toBe(-1);
    expect(formatInspectorLines(snapshot).join('\n')).toContain('gpu       n/a');
  });

  it('uses the memory array when object/texture counters are absent', () => {
    const snapshot = collectInspector({
      memory_stats: () => [0, 9, 2, 12, 0, 4, 0, 3],
      scene_stats: () => [1, 0, 0],
    });
    expect(snapshot.objects).toBe(9);
    expect(snapshot.groups).toBe(2);
    expect(snapshot.textures).toBe(4);
    expect(snapshot.instanceCapacity).toBe(12);
  });
});

describe('inspector formatting', () => {
  it('formats heap bytes in MB and keeps one decimal below ten', () => {
    expect(formatBytes(0)).toBe('0 MB');
    expect(formatBytes(4_500_000)).toBe('4.3 MB');
    expect(formatBytes(28 * 1024 * 1024)).toBe('28 MB');
  });

  it('renders the draw, state, memory and GPU lines', () => {
    const lines = formatInspectorLines(collectInspector(fullEngine()));
    expect(lines).toHaveLength(8);
    expect(lines[1]).toContain('59.9');
    expect(lines[1]).toContain('0.42 ms');
    expect(lines[2]).toContain('21');
    expect(lines[2]).toContain('3');
    expect(lines[5]).toContain('sort 1/0');
    expect(lines[6]).toContain('4.3 MB');
    expect(lines[6]).toContain('cap 64');
    expect(lines[7]).toContain('0.80 ms');
  });
});
