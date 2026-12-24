/**
 * Geometry Merging - Combine multiple geometries for batch rendering
 */

import { Vec3 } from './math/Vec3.js';
import { Geometry } from './Geometry.js';

export interface MergeableMesh {
    geometry: Geometry;
    position: Vec3;
    rotation?: Vec3;
    scale?: Vec3;
    materialIndex?: number;
}

export class GeometryMerger {
    /**
     * Merge multiple geometries into a single geometry
     */
    static merge(meshes: MergeableMesh[]): Geometry {
        let totalVertices = 0;
        let totalIndices = 0;
        
        // Count totals
        for (const mesh of meshes) {
            totalVertices += mesh.geometry.getVertexCount();
            totalIndices += mesh.geometry.getIndices().length;
        }
        
        // Allocate arrays
        const vertices = new Float32Array(totalVertices * 3);
        const normals = new Float32Array(totalVertices * 3);
        const uvs = new Float32Array(totalVertices * 2);
        const indices = new Uint32Array(totalIndices);
        
        let vertexOffset = 0;
        let indexOffset = 0;
        let vertexCount = 0;
        
        // Merge data
        for (const mesh of meshes) {
            const geo = mesh.geometry;
            const pos = mesh.position;
            const scale = mesh.scale || new Vec3(1, 1, 1);
            
            const geoVertices = geo.getVertices();
            const geoNormals = geo.getNormals();
            const geoUVs = geo.getUVs();
            const geoIndices = geo.getIndices();
            
            // Copy and transform vertices
            for (let i = 0; i < geoVertices.length; i += 3) {
                vertices[vertexOffset + i] = geoVertices[i] * scale.x + pos.x;
                vertices[vertexOffset + i + 1] = geoVertices[i + 1] * scale.y + pos.y;
                vertices[vertexOffset + i + 2] = geoVertices[i + 2] * scale.z + pos.z;
            }
            
            // Copy normals
            if (geoNormals.length > 0) {
                normals.set(geoNormals, vertexOffset);
            }
            
            // Copy UVs
            if (geoUVs.length > 0) {
                uvs.set(geoUVs, vertexOffset * 2 / 3);
            }
            
            // Copy and offset indices
            for (let i = 0; i < geoIndices.length; i++) {
                indices[indexOffset + i] = geoIndices[i] + vertexCount;
            }
            
            vertexOffset += geoVertices.length;
            indexOffset += geoIndices.length;
            vertexCount += geo.getVertexCount();
        }
        
        return new Geometry(vertices, indices, normals, uvs);
    }
    
    /**
     * Merge geometries with the same material
     */
    static mergeByMaterial(meshes: MergeableMesh[]): Map<number, Geometry> {
        const materialGroups = new Map<number, MergeableMesh[]>();
        
        for (const mesh of meshes) {
            const matIndex = mesh.materialIndex || 0;
            if (!materialGroups.has(matIndex)) {
                materialGroups.set(matIndex, []);
            }
            materialGroups.get(matIndex)!.push(mesh);
        }
        
        const merged = new Map<number, Geometry>();
        for (const [matIndex, group] of materialGroups) {
            merged.set(matIndex, this.merge(group));
        }
        
        return merged;
    }
    
    /**
     * Merge with bounding box preservation
     */
    static mergeWithBounds(meshes: MergeableMesh[]): {
        geometry: Geometry;
        bounds: { min: Vec3; max: Vec3; center: Vec3; size: Vec3 };
    } {
        const geometry = this.merge(meshes);
        
        // Calculate bounds
        const vertices = geometry.getVertices();
        const min = new Vec3(Infinity, Infinity, Infinity);
        const max = new Vec3(-Infinity, -Infinity, -Infinity);
        
        for (let i = 0; i < vertices.length; i += 3) {
            min.x = Math.min(min.x, vertices[i]);
            min.y = Math.min(min.y, vertices[i + 1]);
            min.z = Math.min(min.z, vertices[i + 2]);
            max.x = Math.max(max.x, vertices[i]);
            max.y = Math.max(max.y, vertices[i + 1]);
            max.z = Math.max(max.z, vertices[i + 2]);
        }
        
        const center = new Vec3(
            (min.x + max.x) / 2,
            (min.y + max.y) / 2,
            (min.z + max.z) / 2
        );
        
        const size = new Vec3(
            max.x - min.x,
            max.y - min.y,
            max.z - min.z
        );
        
        return {
            geometry,
            bounds: { min, max, center, size }
        };
    }
    
    /**
     * Create LOD geometries by simplifying
     */
    static createLODLevels(
        geometry: Geometry,
        levels: number = 3
    ): Geometry[] {
        const lodGeometries: Geometry[] = [geometry];
        
        // Simple LOD by reducing indices (keeping every Nth triangle)
        for (let i = 1; i < levels; i++) {
            const factor = Math.pow(2, i);
            const originalIndices = geometry.getIndices();
            const vertices = geometry.getVertices();
            const normals = geometry.getNormals();
            const uvs = geometry.getUVs();
            
            // Keep every Nth triangle
            const newIndices: number[] = [];
            for (let j = 0; j < originalIndices.length; j += 3 * factor) {
                if (j + 2 < originalIndices.length) {
                    newIndices.push(
                        originalIndices[j],
                        originalIndices[j + 1],
                        originalIndices[j + 2]
                    );
                }
            }
            
            lodGeometries.push(new Geometry(
                vertices,
                new Uint32Array(newIndices),
                normals,
                uvs
            ));
        }
        
        return lodGeometries;
    }
}

/**
 * Static Geometry - Pre-merged geometry for static scenes
 */
export class StaticGeometry {
    private geometry: Geometry;
    private meshData: any = null;
    private dirty: boolean = true;
    
    constructor() {
        this.geometry = new Geometry(
            new Float32Array(0),
            new Uint32Array(0),
            new Float32Array(0),
            new Float32Array(0)
        );
    }
    
    /**
     * Add geometry to the static batch
     */
    add(mesh: MergeableMesh): void {
        // Merge with existing
        const merged = GeometryMerger.merge([mesh]);
        const existingVertices = this.geometry.getVertices();
        const existingIndices = this.geometry.getIndices();
        
        const newVertices = merged.getVertices();
        const newIndices = merged.getIndices();
        
        // Combine arrays
        const combinedVertices = new Float32Array(existingVertices.length + newVertices.length);
        combinedVertices.set(existingVertices);
        combinedVertices.set(newVertices, existingVertices.length);
        
        const combinedIndices = new Uint32Array(existingIndices.length + newIndices.length);
        combinedIndices.set(existingIndices);
        
        // Offset new indices
        const vertexCount = existingVertices.length / 3;
        for (let i = 0; i < newIndices.length; i++) {
            combinedIndices[existingIndices.length + i] = newIndices[i] + vertexCount;
        }
        
        this.geometry = new Geometry(
            combinedVertices,
            combinedIndices,
            new Float32Array(combinedVertices.length),
            new Float32Array(combinedVertices.length / 3 * 2)
        );
        
        this.dirty = true;
    }
    
    /**
     * Clear all geometry
     */
    clear(): void {
        this.geometry = new Geometry(
            new Float32Array(0),
            new Uint32Array(0),
            new Float32Array(0),
            new Float32Array(0)
        );
        this.dirty = true;
    }
    
    /**
     * Get the merged geometry
     */
    getGeometry(): Geometry {
        return this.geometry;
    }
    
    /**
     * Check if geometry needs rebuild
     */
    isDirty(): boolean {
        return this.dirty;
    }
    
    /**
     * Mark as clean
     */
    markClean(): void {
        this.dirty = false;
    }
    
    /**
     * Get vertex count
     */
    getVertexCount(): number {
        return this.geometry.getVertexCount();
    }
    
    /**
     * Get triangle count
     */
    getTriangleCount(): number {
        return this.geometry.getTriangleCount();
    }
}
