/**
 * Enhanced Material System with PBR Support
 * Extends the base Material with Standard/PBR properties
 */

export class StandardMaterial {
    private color: Float32Array = new Float32Array([1, 1, 1, 1]);
    private emissive: Float32Array = new Float32Array([0, 0, 0]);
    private emissiveIntensity: number = 0;
    private roughness: number = 0.7;
    private metalness: number = 0.0;
    private opacity: number = 1.0;
    private transparent: boolean = false;
    private side: number = 0; // 0=front, 1=back, 2=double
    private wireframe: boolean = false;
    private flatShading: boolean = false;
    
    // Texture references
    private map: any = null;
    private normalMap: any = null;
    private roughnessMap: any = null;
    private metalnessMap: any = null;
    private emissiveMap: any = null;
    private envMap: any = null;
    
    private name: string;
    private needsUpdate: boolean = true;

    constructor(name: string = '') {
        this.name = name;
    }

    // Color
    setColor(r: number, g: number, b: number, a: number = 1): this {
        this.color[0] = r;
        this.color[1] = g;
        this.color[2] = b;
        this.color[3] = a;
        this.needsUpdate = true;
        return this;
    }

    setColorHex(hex: number): this {
        this.color[0] = ((hex >> 16) & 255) / 255;
        this.color[1] = ((hex >> 8) & 255) / 255;
        this.color[2] = (hex & 255) / 255;
        this.needsUpdate = true;
        return this;
    }

    getColor(): Float32Array {
        return this.color;
    }

    // Emissive
    setEmissive(r: number, g: number, b: number): this {
        this.emissive[0] = r;
        this.emissive[1] = g;
        this.emissive[2] = b;
        this.needsUpdate = true;
        return this;
    }

    setEmissiveIntensity(intensity: number): this {
        this.emissiveIntensity = intensity;
        this.needsUpdate = true;
        return this;
    }

    // PBR Properties
    setRoughness(roughness: number): this {
        this.roughness = Math.max(0, Math.min(1, roughness));
        this.needsUpdate = true;
        return this;
    }

    getRoughness(): number {
        return this.roughness;
    }

    setMetalness(metalness: number): this {
        this.metalness = Math.max(0, Math.min(1, metalness));
        this.needsUpdate = true;
        return this;
    }

    getMetalness(): number {
        return this.metalness;
    }

    // Opacity
    setOpacity(opacity: number): this {
        this.opacity = Math.max(0, Math.min(1, opacity));
        this.transparent = this.opacity < 1;
        this.needsUpdate = true;
        return this;
    }

    getOpacity(): number {
        return this.opacity;
    }

    // Side
    setSide(side: 'front' | 'back' | 'double'): this {
        this.side = side === 'front' ? 0 : side === 'back' ? 1 : 2;
        this.needsUpdate = true;
        return this;
    }

    // Wireframe
    setWireframe(wireframe: boolean): this {
        this.wireframe = wireframe;
        this.needsUpdate = true;
        return this;
    }

    // Flat Shading
    setFlatShading(flat: boolean): this {
        this.flatShading = flat;
        this.needsUpdate = true;
        return this;
    }

    // Textures
    setMap(map: any): this {
        this.map = map;
        this.needsUpdate = true;
        return this;
    }

    setNormalMap(map: any): this {
        this.normalMap = map;
        this.needsUpdate = true;
        return this;
    }

    setEnvironmentMap(map: any): this {
        this.envMap = map;
        this.needsUpdate = true;
        return this;
    }

    // Clone
    clone(): StandardMaterial {
        const mat = new StandardMaterial(this.name + '_clone');
        mat.color.set(this.color);
        mat.emissive.set(this.emissive);
        mat.emissiveIntensity = this.emissiveIntensity;
        mat.roughness = this.roughness;
        mat.metalness = this.metalness;
        mat.opacity = this.opacity;
        mat.transparent = this.transparent;
        mat.side = this.side;
        mat.wireframe = this.wireframe;
        mat.flatShading = this.flatShading;
        return mat;
    }

    // Serialization for PHP
    toJSON(): any {
        return {
            name: this.name,
            color: Array.from(this.color),
            emissive: Array.from(this.emissive),
            emissiveIntensity: this.emissiveIntensity,
            roughness: this.roughness,
            metalness: this.metalness,
            opacity: this.opacity,
            transparent: this.transparent,
            side: this.side,
            wireframe: this.wireframe,
            flatShading: this.flatShading
        };
    }

    static fromJSON(json: any): StandardMaterial {
        const mat = new StandardMaterial(json.name);
        if (json.color) mat.setColor(json.color[0], json.color[1], json.color[2], json.color[3] ?? 1);
        if (json.emissive) mat.setEmissive(json.emissive[0], json.emissive[1], json.emissive[2]);
        if (json.emissiveIntensity !== undefined) mat.setEmissiveIntensity(json.emissiveIntensity);
        if (json.roughness !== undefined) mat.setRoughness(json.roughness);
        if (json.metalness !== undefined) mat.setMetalness(json.metalness);
        if (json.opacity !== undefined) mat.setOpacity(json.opacity);
        if (json.wireframe !== undefined) mat.setWireframe(json.wireframe);
        if (json.flatShading !== undefined) mat.setFlatShading(json.flatShading);
        return mat;
    }
}

/**
 * Material presets for quick creation
 */
export const MaterialPresets = {
    // Metals
    gold: () => new StandardMaterial('gold').setColor(1, 0.84, 0).setMetalness(1).setRoughness(0.2),
    silver: () => new StandardMaterial('silver').setColor(0.75, 0.75, 0.75).setMetalness(1).setRoughness(0.1),
    copper: () => new StandardMaterial('copper').setColor(0.72, 0.45, 0.2).setMetalness(1).setRoughness(0.3),
    iron: () => new StandardMaterial('iron').setColor(0.56, 0.56, 0.56).setMetalness(0.9).setRoughness(0.4),
    
    // Plastics
    plastic: (r: number, g: number, b: number) => 
        new StandardMaterial('plastic').setColor(r, g, b).setMetalness(0).setRoughness(0.3),
    
    // Glass
    glass: () => new StandardMaterial('glass').setColor(0.9, 0.9, 0.95).setOpacity(0.3).setMetalness(0.1).setRoughness(0),
    
    // Rubber
    rubber: () => new StandardMaterial('rubber').setColor(0.1, 0.1, 0.1).setMetalness(0).setRoughness(0.9),
    
    // Wood
    wood: () => new StandardMaterial('wood').setColor(0.6, 0.4, 0.2).setMetalness(0).setRoughness(0.8),
    
    // Stone
    stone: () => new StandardMaterial('stone').setColor(0.5, 0.5, 0.5).setMetalness(0).setRoughness(0.9),
    
    // Emissive
    neon: (r: number, g: number, b: number) => 
        new StandardMaterial('neon').setColor(r, g, b).setEmissive(r, g, b).setEmissiveIntensity(2),
    
    // Clearcoat
    clearcoat: (r: number, g: number, b: number) =>
        new StandardMaterial('clearcoat').setColor(r, g, b).setRoughness(0.1).setMetalness(0.8)
};
