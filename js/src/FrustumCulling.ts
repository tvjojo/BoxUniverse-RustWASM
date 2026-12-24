/**
 * Frustum Culling - Only render objects visible in the camera view
 */

import { Vec3 } from './math/Vec3.js';
import { Mat4 } from './math/Mat4.js';

export interface FrustumPlane {
    normal: Vec3;
    distance: number;
}

export class Frustum {
    private planes: FrustumPlane[] = [];
    
    constructor() {
        for (let i = 0; i < 6; i++) {
            this.planes.push({ normal: new Vec3(), distance: 0 });
        }
    }
    
    /**
     * Update frustum from view-projection matrix
     */
    update(viewProjectionMatrix: Mat4): void {
        const m = viewProjectionMatrix.elements;
        
        // Left plane
        this.planes[0].normal.x = m[3] + m[0];
        this.planes[0].normal.y = m[7] + m[4];
        this.planes[0].normal.z = m[11] + m[8];
        this.planes[0].distance = m[15] + m[12];
        
        // Right plane
        this.planes[1].normal.x = m[3] - m[0];
        this.planes[1].normal.y = m[7] - m[4];
        this.planes[1].normal.z = m[11] - m[8];
        this.planes[1].distance = m[15] - m[12];
        
        // Bottom plane
        this.planes[2].normal.x = m[3] + m[1];
        this.planes[2].normal.y = m[7] + m[5];
        this.planes[2].normal.z = m[11] + m[9];
        this.planes[2].distance = m[15] + m[13];
        
        // Top plane
        this.planes[3].normal.x = m[3] - m[1];
        this.planes[3].normal.y = m[7] - m[5];
        this.planes[3].normal.z = m[11] - m[9];
        this.planes[3].distance = m[15] - m[13];
        
        // Near plane
        this.planes[4].normal.x = m[3] + m[2];
        this.planes[4].normal.y = m[7] + m[6];
        this.planes[4].normal.z = m[11] + m[10];
        this.planes[4].distance = m[15] + m[14];
        
        // Far plane
        this.planes[5].normal.x = m[3] - m[2];
        this.planes[5].normal.y = m[7] - m[6];
        this.planes[5].normal.z = m[11] - m[10];
        this.planes[5].distance = m[15] - m[14];
        
        // Normalize planes
        for (const plane of this.planes) {
            const length = plane.normal.length();
            plane.normal.x /= length;
            plane.normal.y /= length;
            plane.normal.z /= length;
            plane.distance /= length;
        }
    }
    
    /**
     * Test if a point is inside the frustum
     */
    containsPoint(point: Vec3): boolean {
        for (const plane of this.planes) {
            const dot = plane.normal.x * point.x + 
                       plane.normal.y * point.y + 
                       plane.normal.z * point.z;
            if (dot + plane.distance < 0) {
                return false;
            }
        }
        return true;
    }
    
    /**
     * Test if a bounding sphere intersects the frustum
     */
    containsSphere(center: Vec3, radius: number): boolean {
        for (const plane of this.planes) {
            const dot = plane.normal.x * center.x + 
                       plane.normal.y * center.y + 
                       plane.normal.z * center.z;
            if (dot + plane.distance < -radius) {
                return false;
            }
        }
        return true;
    }
    
    /**
     * Test if an axis-aligned bounding box intersects the frustum
     */
    containsBox(min: Vec3, max: Vec3): boolean {
        for (const plane of this.planes) {
            // Find the p-vertex (vertex most in direction of plane normal)
            const px = plane.normal.x >= 0 ? max.x : min.x;
            const py = plane.normal.y >= 0 ? max.y : min.y;
            const pz = plane.normal.z >= 0 ? max.z : min.z;
            
            const dot = plane.normal.x * px + 
                       plane.normal.y * py + 
                       plane.normal.z * pz;
            
            if (dot + plane.distance < 0) {
                return false;
            }
        }
        return true;
    }
    
    /**
     * Get the intersection result for detailed testing
     */
    testBox(min: Vec3, max: Vec3): 'outside' | 'inside' | 'intersect' {
        let insideCount = 0;
        
        for (const plane of this.planes) {
            // Test both corners
            const px1 = plane.normal.x >= 0 ? max.x : min.x;
            const py1 = plane.normal.y >= 0 ? max.y : min.y;
            const pz1 = plane.normal.z >= 0 ? max.z : min.z;
            
            const px2 = plane.normal.x >= 0 ? min.x : max.x;
            const py2 = plane.normal.y >= 0 ? min.y : max.y;
            const pz2 = plane.normal.z >= 0 ? min.z : max.z;
            
            const dot1 = plane.normal.x * px1 + 
                        plane.normal.y * py1 + 
                        plane.normal.z * pz1;
            
            const dot2 = plane.normal.x * px2 + 
                        plane.normal.y * py2 + 
                        plane.normal.z * pz2;
            
            if (dot1 + plane.distance < 0) return 'outside';
            if (dot2 + plane.distance >= 0) insideCount++;
        }
        
        return insideCount === 6 ? 'inside' : 'intersect';
    }
    
    /**
     * Clone the frustum
     */
    clone(): Frustum {
        const frustum = new Frustum();
        for (let i = 0; i < 6; i++) {
            frustum.planes[i].normal = this.planes[i].normal.clone();
            frustum.planes[i].distance = this.planes[i].distance;
        }
        return frustum;
    }
}

/**
 * Culling System - manages frustum culling for the scene
 */
export class CullingSystem {
    private frustum: Frustum = new Frustum();
    private enabled: boolean = true;
    private culledCount: number = 0;
    
    constructor() {}
    
    /**
     * Update frustum from camera
     */
    updateFrustum(camera: any): void {
        const viewMatrix = camera.getViewMatrix();
        const projMatrix = camera.getProjectionMatrix();
        const viewProj = projMatrix.multiply(viewMatrix);
        this.frustum.update(viewProj);
    }
    
    /**
     * Test if an object should be rendered
     */
    isVisible(position: Vec3, scale: Vec3): boolean {
        if (!this.enabled) return true;
        
        const halfSize = new Vec3(
            scale.x / 2,
            scale.y / 2,
            scale.z / 2
        );
        
        const min = new Vec3(
            position.x - halfSize.x,
            position.y - halfSize.y,
            position.z - halfSize.z
        );
        
        const max = new Vec3(
            position.x + halfSize.x,
            position.y + halfSize.y,
            position.z + halfSize.z
        );
        
        return this.frustum.containsBox(min, max);
    }
    
    /**
     * Filter visible objects from a list
     */
    filterVisible(objects: Array<{ position: Vec3; scale: Vec3 }>): Array<{ position: Vec3; scale: Vec3 }> {
        if (!this.enabled) return objects;
        
        this.culledCount = 0;
        const visible: Array<{ position: Vec3; scale: Vec3 }> = [];
        
        for (const obj of objects) {
            if (this.isVisible(obj.position, obj.scale)) {
                visible.push(obj);
            } else {
                this.culledCount++;
            }
        }
        
        return visible;
    }
    
    /**
     * Enable/disable culling
     */
    setEnabled(enabled: boolean): void {
        this.enabled = enabled;
    }
    
    isEnabled(): boolean {
        return this.enabled;
    }
    
    /**
     * Get number of objects culled in last frame
     */
    getCulledCount(): number {
        return this.culledCount;
    }
    
    /**
     * Get the frustum for debugging
     */
    getFrustum(): Frustum {
        return this.frustum;
    }
}
