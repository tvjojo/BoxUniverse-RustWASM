/**
 * Shader Cache - Cache compiled shaders to avoid recompilation
 */

export interface CachedShader {
    program: WebGLProgram;
    uniforms: Map<string, WebGLUniformLocation>;
    attributes: Map<string, number>;
    vertexSource: string;
    fragmentSource: string;
    lastUsed: number;
    useCount: number;
}

export class ShaderCache {
    private cache: Map<string, CachedShader> = new Map();
    private gl: WebGL2RenderingContext;
    private maxCacheSize: number;
    private compilationStats = {
        totalCompilations: 0,
        cacheHits: 0,
        cacheMisses: 0,
        totalCompileTime: 0
    };
    
    constructor(gl: WebGL2RenderingContext, maxCacheSize: number = 50) {
        this.gl = gl;
        this.maxCacheSize = maxCacheSize;
    }
    
    /**
     * Generate cache key from sources
     */
    private generateKey(vertexSource: string, fragmentSource: string): string {
        // Simple hash - could use better hashing
        let hash = 0;
        const str = vertexSource + fragmentSource;
        for (let i = 0; i < str.length; i++) {
            const char = str.charCodeAt(i);
            hash = ((hash << 5) - hash) + char;
            hash = hash & hash; // Convert to 32bit integer
        }
        return hash.toString(16);
    }
    
    /**
     * Get or compile a shader program
     */
    getOrCompile(vertexSource: string, fragmentSource: string): CachedShader | null {
        const key = this.generateKey(vertexSource, fragmentSource);
        
        // Check cache
        if (this.cache.has(key)) {
            const cached = this.cache.get(key)!;
            cached.lastUsed = Date.now();
            cached.useCount++;
            this.compilationStats.cacheHits++;
            return cached;
        }
        
        // Compile new shader
        this.compilationStats.cacheMisses++;
        const startTime = performance.now();
        
        const program = this.compileProgram(vertexSource, fragmentSource);
        if (!program) return null;
        
        const compileTime = performance.now() - startTime;
        this.compilationStats.totalCompileTime += compileTime;
        this.compilationStats.totalCompilations++;
        
        // Cache the shader
        const cached: CachedShader = {
            program,
            uniforms: this.extractUniforms(program),
            attributes: this.extractAttributes(program),
            vertexSource,
            fragmentSource,
            lastUsed: Date.now(),
            useCount: 1
        };
        
        // Evict old shaders if cache is full
        if (this.cache.size >= this.maxCacheSize) {
            this.evictOldest();
        }
        
        this.cache.set(key, cached);
        
        console.log(`Shader compiled in ${compileTime.toFixed(2)}ms (cache size: ${this.cache.size})`);
        
        return cached;
    }
    
    /**
     * Compile a shader program
     */
    private compileProgram(vertexSource: string, fragmentSource: string): WebGLProgram | null {
        const vertexShader = this.compileShader(this.gl.VERTEX_SHADER, vertexSource);
        if (!vertexShader) return null;
        
        const fragmentShader = this.compileShader(this.gl.FRAGMENT_SHADER, fragmentSource);
        if (!fragmentShader) {
            this.gl.deleteShader(vertexShader);
            return null;
        }
        
        const program = this.gl.createProgram();
        if (!program) return null;
        
        this.gl.attachShader(program, vertexShader);
        this.gl.attachShader(program, fragmentShader);
        this.gl.linkProgram(program);
        
        if (!this.gl.getProgramParameter(program, this.gl.LINK_STATUS)) {
            console.error('Shader link error:', this.gl.getProgramInfoLog(program));
            this.gl.deleteProgram(program);
            return null;
        }
        
        // Clean up shaders (they're linked to program now)
        this.gl.deleteShader(vertexShader);
        this.gl.deleteShader(fragmentShader);
        
        return program;
    }
    
    /**
     * Compile a single shader
     */
    private compileShader(type: number, source: string): WebGLShader | null {
        const shader = this.gl.createShader(type);
        if (!shader) return null;
        
        this.gl.shaderSource(shader, source);
        this.gl.compileShader(shader);
        
        if (!this.gl.getShaderParameter(shader, this.gl.COMPILE_STATUS)) {
            console.error('Shader compile error:', this.gl.getShaderInfoLog(shader));
            this.gl.deleteShader(shader);
            return null;
        }
        
        return shader;
    }
    
    /**
     * Extract all uniform locations from a program
     */
    private extractUniforms(program: WebGLProgram): Map<string, WebGLUniformLocation> {
        const uniforms = new Map<string, WebGLUniformLocation>();
        const uniformCount = this.gl.getProgramParameter(program, this.gl.ACTIVE_UNIFORMS);
        
        for (let i = 0; i < uniformCount; i++) {
            const info = this.gl.getActiveUniform(program, i);
            if (info) {
                const location = this.gl.getUniformLocation(program, info.name);
                if (location) {
                    uniforms.set(info.name, location);
                }
            }
        }
        
        return uniforms;
    }
    
    /**
     * Extract all attribute locations from a program
     */
    private extractAttributes(program: WebGLProgram): Map<string, number> {
        const attributes = new Map<string, number>();
        const attribCount = this.gl.getProgramParameter(program, this.gl.ACTIVE_ATTRIBUTES);
        
        for (let i = 0; i < attribCount; i++) {
            const info = this.gl.getActiveAttrib(program, i);
            if (info) {
                const location = this.gl.getAttribLocation(program, info.name);
                if (location >= 0) {
                    attributes.set(info.name, location);
                }
            }
        }
        
        return attributes;
    }
    
    /**
     * Evict the oldest unused shader
     */
    private evictOldest(): void {
        let oldestKey: string | null = null;
        let oldestTime = Infinity;
        
        for (const [key, cached] of this.cache) {
            if (cached.lastUsed < oldestTime) {
                oldestTime = cached.lastUsed;
                oldestKey = key;
            }
        }
        
        if (oldestKey) {
            const cached = this.cache.get(oldestKey)!;
            this.gl.deleteProgram(cached.program);
            this.cache.delete(oldestKey);
        }
    }
    
    /**
     * Get a cached shader
     */
    get(key: string): CachedShader | undefined {
        return this.cache.get(key);
    }
    
    /**
     * Check if a shader is cached
     */
    has(vertexSource: string, fragmentSource: string): boolean {
        const key = this.generateKey(vertexSource, fragmentSource);
        return this.cache.has(key);
    }
    
    /**
     * Clear the cache
     */
    clear(): void {
        for (const cached of this.cache.values()) {
            this.gl.deleteProgram(cached.program);
        }
        this.cache.clear();
    }
    
    /**
     * Get cache statistics
     */
    getStats(): {
        size: number;
        maxSize: number;
        hitRate: number;
        totalCompilations: number;
        averageCompileTime: number;
    } {
        const totalRequests = this.compilationStats.cacheHits + this.compilationStats.cacheMisses;
        const hitRate = totalRequests > 0 ? this.compilationStats.cacheHits / totalRequests : 0;
        const avgCompileTime = this.compilationStats.totalCompilations > 0 
            ? this.compilationStats.totalCompileTime / this.compilationStats.totalCompilations 
            : 0;
        
        return {
            size: this.cache.size,
            maxSize: this.maxCacheSize,
            hitRate,
            totalCompilations: this.compilationStats.totalCompilations,
            averageCompileTime: avgCompileTime
        };
    }
    
    /**
     * Get all cached shader keys
     */
    getKeys(): string[] {
        return Array.from(this.cache.keys());
    }
}

/**
 * Material Cache - Cache materials to avoid duplicates
 */
export class MaterialCache {
    private cache: Map<string, any> = new Map();
    
    constructor() {}
    
    /**
     * Get or create a material
     */
    getOrCreate(key: string, factory: () => any): any {
        if (this.cache.has(key)) {
            return this.cache.get(key);
        }
        
        const material = factory();
        this.cache.set(key, material);
        return material;
    }
    
    /**
     * Get a cached material
     */
    get(key: string): any {
        return this.cache.get(key);
    }
    
    /**
     * Check if material is cached
     */
    has(key: string): boolean {
        return this.cache.has(key);
    }
    
    /**
     * Clear the cache
     */
    clear(): void {
        this.cache.clear();
    }
    
    /**
     * Get cache size
     */
    get size(): number {
        return this.cache.size;
    }
}
