/**
 * Geometry: Mesh geometry data
 */

/**
 * Geometry class for mesh data
 */
export class Geometry {
  private vertices: Float32Array;
  private indices: Uint32Array;
  private normals: Float32Array;
  private uvs: Float32Array;

  /**
   * Create a new Geometry
   *
   * @param vertices - Vertex positions
   * @param indices - Triangle indices
   * @param normals - Vertex normals
   * @param uvs - Texture coordinates
   */
  constructor(
    vertices: Float32Array,
    indices: Uint32Array,
    normals?: Float32Array,
    uvs?: Float32Array
  ) {
    this.vertices = vertices;
    this.indices = indices;
    this.normals = normals || new Float32Array(vertices.length);
    this.uvs = uvs || new Float32Array((vertices.length / 3) * 2);
  }

  /**
   * Get vertices
   */
  getVertices(): Float32Array {
    return this.vertices;
  }

  /**
   * Get indices
   */
  getIndices(): Uint32Array {
    return this.indices;
  }

  /**
   * Get normals
   */
  getNormals(): Float32Array {
    return this.normals;
  }

  /**
   * Get UVs
   */
  getUVs(): Float32Array {
    return this.uvs;
  }

  /**
   * Get vertex count
   */
  getVertexCount(): number {
    return this.vertices.length / 3;
  }

  /**
   * Get triangle count
   */
  getTriangleCount(): number {
    return this.indices.length / 3;
  }

  /**
   * Create a box geometry
   *
   * @param width - Width
   * @param height - Height
   * @param depth - Depth
   */
  static box(width: number = 1, height: number = 1, depth: number = 1): Geometry {
    const w = width / 2;
    const h = height / 2;
    const d = depth / 2;

    const vertices = new Float32Array([
      // Front face
      -w, -h, d, w, -h, d, w, h, d, -w, h, d,
      // Back face
      -w, -h, -d, -w, h, -d, w, h, -d, w, -h, -d,
      // Top face
      -w, h, -d, -w, h, d, w, h, d, w, h, -d,
      // Bottom face
      -w, -h, -d, w, -h, -d, w, -h, d, -w, -h, d,
      // Right face
      w, -h, -d, w, h, -d, w, h, d, w, -h, d,
      // Left face
      -w, -h, -d, -w, -h, d, -w, h, d, -w, h, -d,
    ]);

    const indices = new Uint32Array([
      0, 1, 2, 0, 2, 3, // Front
      4, 5, 6, 4, 6, 7, // Back
      8, 9, 10, 8, 10, 11, // Top
      12, 13, 14, 12, 14, 15, // Bottom
      16, 17, 18, 16, 18, 19, // Right
      20, 21, 22, 20, 22, 23, // Left
    ]);

    const normals = new Float32Array([
      // Front face
      0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1,
      // Back face
      0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0, -1,
      // Top face
      0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0,
      // Bottom face
      0, -1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0,
      // Right face
      1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0,
      // Left face
      -1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0,
    ]);

    const uvs = new Float32Array([
      // Front face
      0, 0, 1, 0, 1, 1, 0, 1,
      // Back face
      1, 0, 1, 1, 0, 1, 0, 0,
      // Top face
      0, 1, 0, 0, 1, 0, 1, 1,
      // Bottom face
      0, 0, 1, 0, 1, 1, 0, 1,
      // Right face
      0, 0, 1, 0, 1, 1, 0, 1,
      // Left face
      1, 0, 1, 1, 0, 1, 0, 0,
    ]);

    return new Geometry(vertices, indices, normals, uvs);
  }

  /**
   * Create a sphere geometry
   *
   * @param radius - Radius
   * @param widthSegments - Width segments
   * @param heightSegments - Height segments
   */
  static sphere(radius: number = 1, widthSegments: number = 32, heightSegments: number = 16): Geometry {
    const vertices: number[] = [];
    const indices: number[] = [];
    const normals: number[] = [];
    const uvs: number[] = [];

    for (let y = 0; y <= heightSegments; y++) {
      const v = y / heightSegments;
      const phi = v * Math.PI;

      for (let x = 0; x <= widthSegments; x++) {
        const u = x / widthSegments;
        const theta = u * Math.PI * 2;

        const px = -radius * Math.cos(theta) * Math.sin(phi);
        const py = radius * Math.cos(phi);
        const pz = radius * Math.sin(theta) * Math.sin(phi);

        vertices.push(px, py, pz);
        normals.push(px / radius, py / radius, pz / radius);
        uvs.push(u, v);
      }
    }

    for (let y = 0; y < heightSegments; y++) {
      for (let x = 0; x < widthSegments; x++) {
        const a = y * (widthSegments + 1) + x;
        const b = a + widthSegments + 1;

        indices.push(a, b, a + 1);
        indices.push(b, b + 1, a + 1);
      }
    }

    return new Geometry(
      new Float32Array(vertices),
      new Uint32Array(indices),
      new Float32Array(normals),
      new Float32Array(uvs)
    );
  }

  /**
   * Create a plane geometry
   *
   * @param width - Width
   * @param height - Height
   */
  static plane(width: number = 1, height: number = 1): Geometry {
    const w = width / 2;
    const h = height / 2;

    const vertices = new Float32Array([
      -w, 0, -h,
      w, 0, -h,
      w, 0, h,
      -w, 0, h,
    ]);

    const indices = new Uint32Array([
      0, 1, 2,
      0, 2, 3,
    ]);

    const normals = new Float32Array([
      0, 1, 0,
      0, 1, 0,
      0, 1, 0,
      0, 1, 0,
    ]);

    const uvs = new Float32Array([
      0, 0,
      1, 0,
      1, 1,
      0, 1,
    ]);

    return new Geometry(vertices, indices, normals, uvs);
  }

  /**
   * Destroy the geometry
   */
  destroy(): void {
    // Nothing to clean up (CPU arrays are garbage collected)
  }
}
