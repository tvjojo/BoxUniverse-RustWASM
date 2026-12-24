/**
 * LOD (Level of Detail) System - Render different detail levels based on distance
 */

import { Vec3 } from './math/Vec3.js';
import { Geometry } from './Geometry.js';
import { Material } from './Material.js';

export interface LODLevel {
    geometry: Geometry;
    material: Material;
    distance: number; // Switch distance
    mesh?: any; // The mesh object
}

export class LODObject {
    private position: Vec3 = new Vec3();
    private levels: LODLevel[] = [];
    private currentLevel: number = 0;
    private visible: boolean = true;
    private autoUpdate: boolean = true;
    
    constructor() {}
    
    /**
     * Add a LOD level
     */
    addLevel(geometry: Geometry, material: Material, distance: number): this {
        this.levels.push({
            geometry,
            material,
            distance
        });
        
        // Sort by distance (closest first)
        this.levels.sort((a, b) => a.distance - b.distance);
        
        return this;
    }
    
    /**
     * Update LOD based on camera distance
     */
    update(cameraPosition: Vec3): void {
        if (!this.visible || this.levels.length === 0) return;
        
        const distance = this.position.distanceTo(cameraPosition);
        
        // Find appropriate level
        let newLevel = 0;
        for (let i = this.levels.length - 1; i >= 0; i--) {
            if (distance >= this.levels[i].distance) {
                newLevel = i;
                break;
            }
        }
        
        // Update meshes if level changed
        if (newLevel !== this.currentLevel) {
            this.setLevel(newLevel);
        }
    }
    
    /**
     * Set the current LOD level
     */
    setLevel(level: number): void {
        if (level < 0 || level >= this.levels.length) return;
        
        // Hide all levels
        for (let i = 0; i < this.levels.length; i++) {
            if (this.levels[i].mesh) {
                this.levels[i].mesh!.visible = (i === level);
            }
        }
        
        this.currentLevel = level;
    }
    
    /**
     * Get current LOD level
     */
    getCurrentLevel(): number {
        return this.currentLevel;
    }
    
    /**
     * Get current level info
     */
    getCurrentLevelInfo(): LODLevel | null {
        return this.levels[this.currentLevel] || null;
    }
    
    /**
     * Set position
     */
    setPosition(x: number, y: number, z: number): this {
        this.position.set(x, y, z);
        return this;
    }
    
    /**
     * Get position
     */
    getPosition(): Vec3 {
        return this.position;
    }
    
    /**
     * Set visibility
     */
    setVisible(visible: boolean): void {
        this.visible = visible;
        for (const level of this.levels) {
            if (level.mesh) {
                level.mesh.visible = visible;
            }
        }
    }
    
    /**
     * Get visibility
     */
    isVisible(): boolean {
        return this.visible;
    }
    
    /**
     * Set mesh for a level
     */
    setMesh(level: number, mesh: any): void {
        if (level >= 0 && level < this.levels.length) {
            this.levels[level].mesh = mesh;
        }
    }
    
    /**
     * Get level count
     */
    getLevelCount(): number {
        return this.levels.length;
    }
    
    /**
     * Force update
     */
    forceUpdate(cameraPosition: Vec3): void {
        this.currentLevel = -1;
        this.update(cameraPosition);
    }
}

/**
 * LOD Manager - Manages all LOD objects in the scene
 */
export class LODManager {
    private objects: LODObject[] = [];
    private enabled: boolean = true;
    private stats = {
        totalObjects: 0,
        visibleObjects: 0,
        levelChanges: 0
    };
    
    constructor() {}
    
    /**
     * Add a LOD object
     */
    addObject(obj: LODObject): void {
        this.objects.push(obj);
    }
    
    /**
     * Remove a LOD object
     */
    removeObject(obj: LODObject): void {
        const index = this.objects.indexOf(obj);
        if (index >= 0) {
            this.objects.splice(index, 1);
        }
    }
    
    /**
     * Update all LOD objects
     */
    update(cameraPosition: Vec3): void {
        if (!this.enabled) return;
        
        this.stats.visibleObjects = 0;
        this.stats.levelChanges = 0;
        
        for (const obj of this.objects) {
            if (obj.isVisible()) {
                const oldLevel = obj.getCurrentLevel();
                obj.update(cameraPosition);
                this.stats.visibleObjects++;
                
                if (obj.getCurrentLevel() !== oldLevel) {
                    this.stats.levelChanges++;
                }
            }
        }
        
        this.stats.totalObjects = this.objects.length;
    }
    
    /**
     * Get statistics
     */
    getStats(): typeof this.stats {
        return { ...this.stats };
    }
    
    /**
     * Enable/disable LOD system
     */
    setEnabled(enabled: boolean): void {
        this.enabled = enabled;
    }
    
    isEnabled(): boolean {
        return this.enabled;
    }
    
    /**
     * Clear all objects
     */
    clear(): void {
        this.objects = [];
    }
    
    /**
     * Get object count
     */
    getObjectCount(): number {
        return this.objects.length;
    }
}

/**
 * LOD Presets - Common LOD configurations
 */
export class LODPresets {
    /**
     * Create a simple 3-level LOD for a box
     */
    static createBoxLOD(
        highDetail: { geometry: Geometry; material: Material },
        mediumDetail: { geometry: Geometry; material: Material },
        lowDetail: { geometry: Geometry; material: Material }
    ): LODObject {
        const lod = new LODObject();
        lod.addLevel(highDetail.geometry, highDetail.material, 0);
        lod.addLevel(mediumDetail.geometry, mediumDetail.material, 10);
        lod.addLevel(lowDetail.geometry, lowDetail.material, 25);
        return lod;
    }
    
    /**
     * Create LOD for terrain
     */
    static createTerrainLOD(
        highDetail: { geometry: Geometry; material: Material },
        lowDetail: { geometry: Geometry; material: Material }
    ): LODObject {
        const lod = new LODObject();
        lod.addLevel(highDetail.geometry, highDetail.material, 0);
        lod.addLevel(lowDetail.geometry, lowDetail.material, 50);
        return lod;
    }
    
    /**
     * Create LOD for buildings
     */
    static createBuildingLOD(
        highDetail: { geometry: Geometry; material: Material },
        mediumDetail: { geometry: Geometry; material: Material },
        lowDetail: { geometry: Geometry; material: Material }
    ): LODObject {
        const lod = new LODObject();
        lod.addLevel(highDetail.geometry, highDetail.material, 0);
        lod.addLevel(mediumDetail.geometry, mediumDetail.material, 15);
        lod.addLevel(lowDetail.geometry, lowDetail.material, 30);
        return lod;
    }
    
    /**
     * Create LOD for characters
     */
    static createCharacterLOD(
        highDetail: { geometry: Geometry; material: Material },
        lowDetail: { geometry: Geometry; material: Material }
    ): LODObject {
        const lod = new LODObject();
        lod.addLevel(highDetail.geometry, highDetail.material, 0);
        lod.addLevel(lowDetail.geometry, lowDetail.material, 20);
        return lod;
    }
}
