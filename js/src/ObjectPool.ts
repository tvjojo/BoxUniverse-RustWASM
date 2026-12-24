/**
 * Object Pool - Reuse objects to reduce garbage collection
 */

export class ObjectPool<T> {
    private pool: T[] = [];
    private active: Set<T> = new Set();
    private factory: () => T;
    private reset: (obj: T) => void;
    private initialSize: number;
    private maxSize: number;
    
    constructor(
        factory: () => T,
        reset: (obj: T) => void,
        initialSize: number = 10,
        maxSize: number = 1000
    ) {
        this.factory = factory;
        this.reset = reset;
        this.initialSize = initialSize;
        this.maxSize = maxSize;
        
        // Pre-populate pool
        for (let i = 0; i < initialSize; i++) {
            this.pool.push(this.factory());
        }
    }
    
    /**
     * Get an object from the pool
     */
    acquire(): T {
        let obj: T;
        
        if (this.pool.length > 0) {
            obj = this.pool.pop()!;
        } else {
            obj = this.factory();
        }
        
        this.active.add(obj);
        return obj;
    }
    
    /**
     * Return an object to the pool
     */
    release(obj: T): void {
        if (this.active.has(obj)) {
            this.active.delete(obj);
            
            if (this.pool.length < this.maxSize) {
                this.reset(obj);
                this.pool.push(obj);
            }
        }
    }
    
    /**
     * Release all active objects
     */
    releaseAll(): void {
        for (const obj of this.active) {
            if (this.pool.length < this.maxSize) {
                this.reset(obj);
                this.pool.push(obj);
            }
        }
        this.active.clear();
    }
    
    /**
     * Get number of available objects
     */
    get available(): number {
        return this.pool.length;
    }
    
    /**
     * Get number of active objects
     */
    get activeCount(): number {
        return this.active.size;
    }
    
    /**
     * Get total objects (available + active)
     */
    get total(): number {
        return this.pool.length + this.active.size;
    }
    
    /**
     * Pre-warm the pool
     */
    prewarm(count: number): void {
        for (let i = 0; i < count && this.pool.length < this.maxSize; i++) {
            this.pool.push(this.factory());
        }
    }
    
    /**
     * Shrink pool to specified size
     */
    shrink(targetSize: number): void {
        while (this.pool.length > targetSize) {
            this.pool.pop();
        }
    }
}

/**
 * Vector3 Pool - Specialized pool for Vec3 objects
 */
export class Vec3Pool extends ObjectPool<{ x: number; y: number; z: number }> {
    constructor(initialSize: number = 100, maxSize: number = 10000) {
        super(
            () => ({ x: 0, y: 0, z: 0 }),
            (obj) => { obj.x = 0; obj.y = 0; obj.z = 0; },
            initialSize,
            maxSize
        );
    }
    
    /**
     * Get a Vec3 with specific values
     */
    get(x: number = 0, y: number = 0, z: number = 0): { x: number; y: number; z: number } {
        const v = this.acquire();
        v.x = x;
        v.y = y;
        v.z = z;
        return v;
    }
}

/**
 * Matrix Pool - Specialized pool for Mat4 objects
 */
export class Mat4Pool extends ObjectPool<Float32Array> {
    constructor(initialSize: number = 50, maxSize: number = 1000) {
        super(
            () => new Float32Array(16),
            (arr) => {
                arr.fill(0);
                arr[0] = arr[5] = arr[10] = arr[15] = 1;
            },
            initialSize,
            maxSize
        );
    }
    
    /**
     * Get an identity matrix
     */
    getIdentity(): Float32Array {
        const m = this.acquire();
        m.fill(0);
        m[0] = m[5] = m[10] = m[15] = 1;
        return m;
    }
}

/**
 * Generic reusable object pool with automatic cleanup
 */
export class AutoPool<T> {
    private pool: T[] = [];
    private active: Map<T, number> = new Map(); // obj -> timeout
    private factory: () => T;
    private reset: (obj: T) => void;
    private maxSize: number;
    private autoReleaseTime: number; // ms
    
    constructor(
        factory: () => T,
        reset: (obj: T) => void,
        maxSize: number = 100,
        autoReleaseTime: number = 5000
    ) {
        this.factory = factory;
        this.reset = reset;
        this.maxSize = maxSize;
        this.autoReleaseTime = autoReleaseTime;
    }
    
    acquire(): T {
        let obj: T;
        
        if (this.pool.length > 0) {
            obj = this.pool.pop()!;
        } else {
            obj = this.factory();
        }
        
        this.active.set(obj, Date.now());
        return obj;
    }
    
    release(obj: T): void {
        if (this.active.has(obj)) {
            this.active.delete(obj);
            this.reset(obj);
            this.pool.push(obj);
        }
    }
    
    /**
     * Release objects that have been active too long
     */
    cleanup(): number {
        const now = Date.now();
        let released = 0;
        
        for (const [obj, startTime] of this.active) {
            if (now - startTime > this.autoReleaseTime && this.pool.length < this.maxSize) {
                this.active.delete(obj);
                this.reset(obj);
                this.pool.push(obj);
                released++;
            }
        }
        
        return released;
    }
    
    get available(): number {
        return this.pool.length;
    }
    
    get activeCount(): number {
        return this.active.size;
    }
}

/**
 * Mesh Pool - Specialized pool for Three.js-like meshes
 */
export class MeshPool {
    private pool: Map<string, ObjectPool<any>> = new Map();
    
    constructor() {}
    
    /**
     * Register a mesh type
     */
    register(type: string, factory: () => any, reset: (obj: any) => void, maxSize: number = 100): void {
        this.pool.set(type, new ObjectPool(factory, reset, 10, maxSize));
    }
    
    /**
     * Get a mesh of specified type
     */
    get(type: string): any {
        const pool = this.pool.get(type);
        return pool ? pool.acquire() : null;
    }
    
    /**
     * Return a mesh to its pool
    */
    release(type: string, mesh: any): void {
        const pool = this.pool.get(type);
        if (pool) pool.release(mesh);
    }
    
    /**
     * Get pool statistics
     */
    getStats(): Record<string, { available: number; active: number }> {
        const stats: Record<string, { available: number; active: number }> = {};
        for (const [type, pool] of this.pool) {
            stats[type] = {
                available: pool.available,
                active: pool.activeCount
            };
        }
        return stats;
    }
}
