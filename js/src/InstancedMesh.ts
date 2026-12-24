/**
 * InstancedMesh - Efficient rendering of many identical objects
 */

import { Vec3 } from './math/Vec3.js';
import { Geometry } from './Geometry.js';
import { Material } from './Material.js';

export interface InstanceData {
    position: Vec3;
    rotation: Vec3;
    scale: Vec3;
    color?: { r: number; g: number; b: number };
}

export class InstancedMesh {
    private geometry: Geometry;
    private material: Material;
    private instances: InstanceData[] = [];
    private maxInstances: number;
    private meshData: any = null;
    private needsUpdate: boolean = true;
    private visible: boolean = true;
    
    // Transform matrices for all instances
    private matrices: Float32Array;
    private colors: Float32Array;
    
    constructor(geometry: Geometry, material: Material, maxInstances: number = 1000) {
        this.geometry = geometry;
        this.material = material;
        this.maxInstances = maxInstances;
        this.matrices = new Float32Array(maxInstances * 16);
        this.colors = new Float32Array(maxInstances * 3);
        
        // Initialize with identity matrices
        for (let i = 0; i < maxInstances; i++) {
            const offset = i * 16;
            this.matrices[offset] = 1;
            this.matrices[offset + 5] = 1;
            this.matrices[offset + 10] = 1;
            this.matrices[offset + 15] = 1;
            this.colors[i * 3] = 1;
            this.colors[i * 3 + 1] = 1;
            this.colors[i * 3 + 2] = 1;
        }
    }
    
    /**
     * Add an instance
     */
    addInstance(data: InstanceData): number {
        if (this.instances.length >= this.maxInstances) {
            console.warn('Max instances reached');
            return -1;
        }
        
        const index = this.instances.length;
        this.instances.push(data);
        this.updateInstanceMatrix(index);
        this.needsUpdate = true;
        
        return index;
    }
    
    /**
     * Remove an instance by index
     */
    removeInstance(index: number): void {
        if (index >= 0 && index < this.instances.length) {
            this.instances.splice(index, 1);
            this.rebuildMatrices();
            this.needsUpdate = true;
        }
    }
    
    /**
     * Update instance transform
     */
    updateInstance(index: number, data: Partial<InstanceData>): void {
        if (index >= 0 && index < this.instances.length) {
            const instance = this.instances[index];
            if (data.position) instance.position = data.position;
            if (data.rotation) instance.rotation = data.rotation;
            if (data.scale) instance.scale = data.scale;
            if (data.color) instance.color = data.color;
            
            this.updateInstanceMatrix(index);
            this.needsUpdate = true;
        }
    }
    
    /**
     * Update a single instance's matrix
     */
    private updateInstanceMatrix(index: number): void {
        const instance = this.instances[index];
        const offset = index * 16;
        
        // Simple TRS matrix construction
        const cosX = Math.cos(instance.rotation.x);
        const sinX = Math.sin(instance.rotation.x);
        const cosY = Math.cos(instance.rotation.y);
        const sinY = Math.sin(instance.rotation.y);
        const cosZ = Math.cos(instance.rotation.z);
        const sinZ = Math.sin(instance.rotation.z);
        
        // Scale
        const sx = instance.scale.x;
        const sy = instance.scale.y;
        const sz = instance.scale.z;
        
        // Rotation * Scale
        const r00 = (cosY * cosZ + sinX * sinY * sinZ) * sx;
        const r01 = (cosZ * sinX * sinY - cosY * sinZ) * sx;
        const r02 = (cosX * sinY * cosZ) * sx;
        
        const r10 = (cosX * sinZ) * sy;
        const r11 = (cosX * cosZ) * sy;
        const r12 = (-sinX) * sy;
        
        const r20 = (cosY * sinX * sinZ - cosZ * sinY) * sz;
        const r21 = (sinY * sinZ + cosY * cosZ * sinX) * sz;
        const r22 = (cosX * cosY) * sz;
        
        // Set matrix elements (column-major)
        this.matrices[offset] = r00;
        this.matrices[offset + 1] = r10;
        this.matrices[offset + 2] = r20;
        this.matrices[offset + 3] = 0;
        
        this.matrices[offset + 4] = r01;
        this.matrices[offset + 5] = r11;
        this.matrices[offset + 6] = r21;
        this.matrices[offset + 7] = 0;
        
        this.matrices[offset + 8] = r02;
        this.matrices[offset + 9] = r12;
        this.matrices[offset + 10] = r22;
        this.matrices[offset + 11] = 0;
        
        this.matrices[offset + 12] = instance.position.x;
        this.matrices[offset + 13] = instance.position.y;
        this.matrices[offset + 14] = instance.position.z;
        this.matrices[offset + 15] = 1;
        
        // Update color
        if (instance.color) {
            this.colors[index * 3] = instance.color.r;
            this.colors[index * 3 + 1] = instance.color.g;
            this.colors[index * 3 + 2] = instance.color.b;
        }
    }
    
    /**
     * Rebuild all matrices from instances
     */
    private rebuildMatrices(): void {
        for (let i = 0; i < this.instances.length; i++) {
            this.updateInstanceMatrix(i);
        }
    }
    
    /**
     * Get instance count
     */
    getCount(): number {
        return this.instances.length;
    }
    
    /**
     * Get max instances
     */
    getMaxCount(): number {
        return this.maxInstances;
    }
    
    /**
     * Get matrices array
     */
    getMatrices(): Float32Array {
        return this.matrices;
    }
    
    /**
     * Get colors array
     */
    getColors(): Float32Array {
        return this.colors;
    }
    
    /**
     * Get geometry
     */
    getGeometry(): Geometry {
        return this.geometry;
    }
    
    /**
     * Get material
     */
    getMaterial(): Material {
        return this.material;
    }
    
    /**
     * Check if needs GPU update
     */
    needsGPUUpdate(): boolean {
        return this.needsUpdate;
    }
    
    /**
     * Mark as updated
     */
    markUpdated(): void {
        this.needsUpdate = false;
    }
    
    /**
     * Set visibility
     */
    setVisible(visible: boolean): void {
        this.visible = visible;
    }
    
    /**
     * Get visibility
     */
    isVisible(): boolean {
        return this.visible;
    }
    
    /**
     * Clear all instances
     */
    clear(): void {
        this.instances = [];
        this.rebuildMatrices();
        this.needsUpdate = true;
    }
    
    /**
     * Batch update instances
     */
    setInstances(instances: InstanceData[]): void {
        this.instances = instances.slice(0, this.maxInstances);
        this.rebuildMatrices();
        this.needsUpdate = true;
    }
    
    /**
     * Get bounding box of all instances
     */
    getBoundingBox(): { min: Vec3; max: Vec3 } | null {
        if (this.instances.length === 0) return null;
        
        const min = new Vec3(Infinity, Infinity, Infinity);
        const max = new Vec3(-Infinity, -Infinity, -Infinity);
        
        for (const instance of this.instances) {
            min.x = Math.min(min.x, instance.position.x - instance.scale.x / 2);
            min.y = Math.min(min.y, instance.position.y - instance.scale.y / 2);
            min.z = Math.min(min.z, instance.position.z - instance.scale.z / 2);
            
            max.x = Math.max(max.x, instance.position.x + instance.scale.x / 2);
            max.y = Math.max(max.y, instance.position.y + instance.scale.y / 2);
            max.z = Math.max(max.z, instance.position.z + instance.scale.z / 2);
        }
        
        return { min, max };
    }
}

/**
 * InstancedMesh presets for common patterns
 */
export class InstancedPresets {
    /**
     * Create a grid of instances
     */
    static grid(
        geometry: Geometry,
        material: Material,
        rows: number,
        cols: number,
        spacing: number = 1
    ): InstancedMesh {
        const mesh = new InstancedMesh(geometry, material, rows * cols);
        
        for (let r = 0; r < rows; r++) {
            for (let c = 0; c < cols; c++) {
                mesh.addInstance({
                    position: new Vec3(
                        (c - cols / 2 + 0.5) * spacing,
                        0,
                        (r - rows / 2 + 0.5) * spacing
                    ),
                    rotation: new Vec3(0, 0, 0),
                    scale: new Vec3(1, 1, 1)
                });
            }
        }
        
        return mesh;
    }
    
    /**
     * Create a forest of trees
     */
    static forest(
        geometry: Geometry,
        material: Material,
        count: number,
        radius: number = 20
    ): InstancedMesh {
        const mesh = new InstancedMesh(geometry, material, count);
        
        for (let i = 0; i < count; i++) {
            const angle = Math.random() * Math.PI * 2;
            const dist = Math.random() * radius;
            
            mesh.addInstance({
                position: new Vec3(
                    Math.cos(angle) * dist,
                    0,
                    Math.sin(angle) * dist
                ),
                rotation: new Vec3(0, Math.random() * Math.PI * 2, 0),
                scale: new Vec3(
                    0.8 + Math.random() * 0.4,
                    0.8 + Math.random() * 0.4,
                    0.8 + Math.random() * 0.4
                )
            });
        }
        
        return mesh;
    }
    
    /**
     * Create particles/stars
     */
    static particles(
        geometry: Geometry,
        material: Material,
        count: number,
        spread: number = 100
    ): InstancedMesh {
        const mesh = new InstancedMesh(geometry, material, count);
        
        for (let i = 0; i < count; i++) {
            mesh.addInstance({
                position: new Vec3(
                    (Math.random() - 0.5) * spread,
                    (Math.random() - 0.5) * spread,
                    (Math.random() - 0.5) * spread
                ),
                rotation: new Vec3(0, 0, 0),
                scale: new Vec3(0.1, 0.1, 0.1)
            });
        }
        
        return mesh;
    }
}
