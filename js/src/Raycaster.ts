/**
 * Raycaster for mouse/object picking
 */

import { Vec3 } from './math/Vec3.js';
import { Mat4 } from './math/Mat4.js';

export interface RaycastResult {
    mesh: any;
    distance: number;
    point: Vec3;
    normal: Vec3;
}

export class Raycaster {
    private origin: Vec3 = new Vec3();
    private direction: Vec3 = new Vec3();
    private near: number = 0;
    private far: number = Infinity;
    
    constructor() {}

    /**
     * Set ray from camera through screen coordinates
     */
    setFromCamera(x: number, y: number, camera: any, canvas: HTMLCanvasElement): this {
        const rect = canvas.getBoundingClientRect();
        const normalizedX = ((x - rect.left) / rect.width) * 2 - 1;
        const normalizedY = -((y - rect.top) / rect.height) * 2 + 1;
        
        // Get camera matrices
        const viewMatrix = camera.getViewMatrix();
        const projMatrix = camera.getProjectionMatrix();
        const viewProj = projMatrix.multiply(viewMatrix);
        const invViewProj = viewProj.invert();
        
        // Create ray in clip space
        const nearPoint = new Vec3(normalizedX, normalizedY, -1);
        const farPoint = new Vec3(normalizedX, normalizedY, 1);
        
        // Transform to world space
        this.origin = this.unproject(nearPoint, invViewProj);
        const farWorld = this.unproject(farPoint, invViewProj);
        
        this.direction = farWorld.subtract(this.origin).normalize();
        
        return this;
    }

    /**
     * Set ray from origin and direction
     */
    set(origin: Vec3, direction: Vec3): this {
        this.origin = origin.clone();
        this.direction = direction.clone().normalize();
        return this;
    }

    /**
     * Unproject a point from normalized device coordinates to world space
     */
    private unproject(point: Vec3, inverseMatrix: Mat4): Vec3 {
        const elements = inverseMatrix.elements;
        
        const x = point.x;
        const y = point.y;
        const z = point.z;
        
        // Manual matrix-vector multiplication
        const w = elements[3] * x + elements[7] * y + elements[11] * z + elements[15];
        
        return new Vec3(
            (elements[0] * x + elements[4] * y + elements[8] * z + elements[12]) / w,
            (elements[1] * x + elements[5] * y + elements[9] * z + elements[13]) / w,
            (elements[2] * x + elements[6] * y + elements[10] * z + elements[14]) / w
        );
    }

    /**
     * Test intersection with a bounding box
     */
    intersectBox(min: Vec3, max: Vec3): { hit: boolean; t: number; point: Vec3 } | null {
        let tmin = -Infinity;
        let tmax = Infinity;
        
        const invDir = new Vec3(
            1 / this.direction.x,
            1 / this.direction.y,
            1 / this.direction.z
        );
        
        const axes = ['x', 'y', 'z'] as const;
        for (const axis of axes) {
            const t1 = ((min as any)[axis] - this.origin[axis]) * invDir[axis];
            const t2 = ((max as any)[axis] - this.origin[axis]) * invDir[axis];
            
            let tminLocal = Math.min(t1, t2);
            let tmaxLocal = Math.max(t1, t2);
            
            tmin = Math.max(tmin, tminLocal);
            tmax = Math.min(tmax, tmaxLocal);
            
            if (tmin > tmax) return null;
        }
        
        if (tmax < 0) return null;
        
        const t = tmin >= 0 ? tmin : tmax;
        const point = new Vec3(
            this.origin.x + this.direction.x * t,
            this.origin.y + this.direction.y * t,
            this.origin.z + this.direction.z * t
        );
        
        return { hit: true, t, point };
    }

    /**
     * Test intersection with a sphere
     */
    intersectSphere(center: Vec3, radius: number): { hit: boolean; t: number; point: Vec3 } | null {
        const oc = this.origin.subtract(center);
        const a = this.direction.dot(this.direction);
        const b = 2 * oc.dot(this.direction);
        const c = oc.dot(oc) - radius * radius;
        
        const discriminant = b * b - 4 * a * c;
        
        if (discriminant < 0) return null;
        
        const t = (-b - Math.sqrt(discriminant)) / (2 * a);
        
        if (t < 0) return null;
        
        const point = new Vec3(
            this.origin.x + this.direction.x * t,
            this.origin.y + this.direction.y * t,
            this.origin.z + this.direction.z * t
        );
        
        return { hit: true, t, point };
    }

    /**
     * Intersect with a list of meshes
     */
    intersectObjects(meshes: any[]): RaycastResult[] {
        const results: RaycastResult[] = [];
        
        for (const mesh of meshes) {
            if (!mesh.isVisible || !mesh.isVisible()) continue;
            
            const pos = mesh.getPosition();
            const scale = mesh.getScale();
            const halfSize = new Vec3(scale.x / 2, scale.y / 2, scale.z / 2);
            
            const min = new Vec3(
                pos.x - halfSize.x,
                pos.y - halfSize.y,
                pos.z - halfSize.z
            );
            const max = new Vec3(
                pos.x + halfSize.x,
                pos.y + halfSize.y,
                pos.z + halfSize.z
            );
            
            const intersection = this.intersectBox(min, max);
            if (intersection && intersection.hit) {
                results.push({
                    mesh,
                    distance: intersection.t,
                    point: intersection.point,
                    normal: new Vec3(0, 1, 0) // Simplified
                });
            }
        }
        
        // Sort by distance
        results.sort((a, b) => a.distance - b.distance);
        
        return results;
    }

    /**
     * Get the closest intersection
     */
    intersectClosest(meshes: any[]): RaycastResult | null {
        const results = this.intersectObjects(meshes);
        return results.length > 0 ? results[0] : null;
    }

    // Getters
    getOrigin(): Vec3 { return this.origin; }
    getDirection(): Vec3 { return this.direction; }
}
