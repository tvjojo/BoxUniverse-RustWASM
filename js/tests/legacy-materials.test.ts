import { describe, expect, it, vi } from 'vitest';
import { Material } from '../src/Material';
import { Texture } from '../src/Texture';

function mockGl() {
  return {
    createTexture: () => ({}),
    bindTexture: vi.fn(),
    texImage2D: vi.fn(),
    texParameteri: vi.fn(),
    generateMipmap: vi.fn(),
    deleteTexture: vi.fn(),
    pixelStorei: vi.fn(),
    TEXTURE_2D: 0x0de1,
    RGBA: 0x1908,
    UNSIGNED_BYTE: 0x1401,
    TEXTURE_WRAP_S: 0x2802,
    TEXTURE_WRAP_T: 0x2803,
    TEXTURE_MIN_FILTER: 0x2801,
    TEXTURE_MAG_FILTER: 0x2800,
    LINEAR: 0x2601,
    LINEAR_MIPMAP_LINEAR: 0x2703,
    REPEAT: 0x2901,
    UNPACK_FLIP_Y_WEBGL: 0x9240,
  } as unknown as WebGL2RenderingContext;
}

describe('legacy Material PBR texture slots', () => {
  it('stores and chains every PBR map slot', () => {
    const gl = mockGl();
    const albedo = new Texture(gl);
    const normal = new Texture(gl);
    const roughness = new Texture(gl);
    const metallic = new Texture(gl);
    const emissive = new Texture(gl);
    const occlusion = new Texture(gl);

    const mat = new Material('pbr')
      .setMap(albedo)
      .setNormalMap(normal)
      .setRoughnessMap(roughness)
      .setMetallicMap(metallic)
      .setEmissiveMap(emissive)
      .setOcclusionMap(occlusion);

    expect(mat.getMap()).toBe(albedo);
    expect(mat.getNormalMap()).toBe(normal);
    expect(mat.getRoughnessMap()).toBe(roughness);
    expect(mat.getMetallicMap()).toBe(metallic);
    expect(mat.getEmissiveMap()).toBe(emissive);
    expect(mat.getOcclusionMap()).toBe(occlusion);

    mat.setMap(null).setNormalMap(null).setOcclusionMap(null);
    expect(mat.getMap()).toBeNull();
    expect(mat.getNormalMap()).toBeNull();
    expect(mat.getOcclusionMap()).toBeNull();
  });

  it('clamps normalScale and occlusionStrength', () => {
    const mat = new Material();
    expect(mat.getNormalScale()).toBe(1);
    expect(mat.getOcclusionStrength()).toBe(1);

    mat.setNormalScale(-3).setOcclusionStrength(4);
    expect(mat.getNormalScale()).toBe(0);
    expect(mat.getOcclusionStrength()).toBe(1);

    mat.setNormalScale(2.5).setOcclusionStrength(-1);
    expect(mat.getNormalScale()).toBe(2.5);
    expect(mat.getOcclusionStrength()).toBe(0);
  });
});

describe('legacy Texture UV transform and mipmaps', () => {
  it('stores independent repeat and offset per texture', () => {
    const gl = mockGl();
    const a = new Texture(gl);
    a.setRepeat(4, 2);
    a.setOffset(0.25, 0.5);
    const b = new Texture(gl);
    b.setRepeat(1);
    b.setOffset(0, 0);

    expect(a.getRepeat()).toEqual([4, 2]);
    expect(a.getOffset()).toEqual([0.25, 0.5]);
    expect(b.getRepeat()).toEqual([1, 1]);
    expect(b.getOffset()).toEqual([0, 0]);
  });

  it('generates a mip chain when the mipmap filter is selected after upload', () => {
    const gl = mockGl();
    const tex = new Texture(gl);
    tex.createSolidColor(1, 1, 1, 1);
    expect(gl.generateMipmap).not.toHaveBeenCalled();

    tex.setFilter('mipmap', 'linear');
    expect(gl.generateMipmap).toHaveBeenCalledTimes(1);
  });
});
