/**
 * Particle System - Create and manage particle effects
 */

import { Vec3 } from './math/Vec3.js';

export interface ParticleConfig {
    position: Vec3;
    count: number;
    lifetime: number;
    speed: { min: number; max: number };
    size: { min: number; max: number };
    color: { start: Float32Array; end: Float32Array };
    gravity: Vec3;
    emissionRate: number;
    spread: number;
    shape: 'sphere' | 'cone' | 'box';
    shapeSize?: Vec3;
    texture?: any;
    additive: boolean;
    fadeOut: boolean;
}

interface Particle {
    position: Vec3;
    velocity: Vec3;
    lifetime: number;
    maxLifetime: number;
    size: number;
    color: Float32Array;
    alpha: number;
    active: boolean;
}

export class ParticleEmitter {
    private config: ParticleConfig;
    private particles: Particle[] = [];
    private meshPool: any[] = [];
    private emitTimer: number = 0;
    private active: boolean = true;
    private parentPosition: Vec3 = new Vec3();

    constructor(config: Partial<ParticleConfig> = {}) {
        this.config = {
            position: config.position || new Vec3(),
            count: config.count || 100,
            lifetime: config.lifetime || 2,
            speed: config.speed || { min: 1, max: 3 },
            size: config.size || { min: 0.1, max: 0.5 },
            color: config.color || {
                start: new Float32Array([1, 0.8, 0.2]),
                end: new Float32Array([1, 0.2, 0])
            },
            gravity: config.gravity || new Vec3(0, -9.8, 0),
            emissionRate: config.emissionRate || 50,
            spread: config.spread || Math.PI / 4,
            shape: config.shape || 'sphere',
            shapeSize: config.shapeSize || new Vec3(1, 1, 1),
            additive: config.additive ?? true,
            fadeOut: config.fadeOut ?? true
        };

        // Pre-allocate particles
        for (let i = 0; i < this.config.count; i++) {
            this.particles.push({
                position: new Vec3(),
                velocity: new Vec3(),
                lifetime: 0,
                maxLifetime: 0,
                size: 0,
                color: new Float32Array(3),
                alpha: 0,
                active: false
            });
        }
    }

    private emitParticle(particle: Particle): void {
        particle.active = true;
        particle.position = this.parentPosition.clone();
        particle.lifetime = this.config.lifetime;
        particle.maxLifetime = this.config.lifetime;

        // Random velocity based on shape
        const speed = this.config.speed.min + Math.random() * (this.config.speed.max - this.config.speed.min);
        
        if (this.config.shape === 'sphere') {
            const theta = Math.random() * Math.PI * 2;
            const phi = Math.acos(2 * Math.random() - 1);
            particle.velocity = new Vec3(
                Math.sin(phi) * Math.cos(theta),
                Math.cos(phi),
                Math.sin(phi) * Math.sin(theta)
            ).multiplyScalar(speed);
        } else if (this.config.shape === 'cone') {
            const angle = Math.random() * this.config.spread;
            const rotY = Math.random() * Math.PI * 2;
            particle.velocity = new Vec3(
                Math.sin(angle) * Math.cos(rotY),
                Math.cos(angle),
                Math.sin(angle) * Math.sin(rotY)
            ).multiplyScalar(speed);
        } else {
            particle.velocity = new Vec3(
                (Math.random() - 0.5) * this.config.spread,
                speed,
                (Math.random() - 0.5) * this.config.spread
            );
        }

        // Random size
        particle.size = this.config.size.min + Math.random() * (this.config.size.max - this.config.size.min);

        // Initialize color
        particle.color[0] = this.config.color.start[0];
        particle.color[1] = this.config.color.start[1];
        particle.color[2] = this.config.color.start[2];
        particle.alpha = 1;
    }

    update(deltaTime: number): void {
        if (!this.active) return;

        // Emit new particles
        this.emitTimer += deltaTime;
        const emitInterval = 1 / this.config.emissionRate;
        
        while (this.emitTimer >= emitInterval) {
            this.emitTimer -= emitInterval;
            
            for (const particle of this.particles) {
                if (!particle.active) {
                    this.emitParticle(particle);
                    break;
                }
            }
        }

        // Update particles
        for (const particle of this.particles) {
            if (!particle.active) continue;

            // Apply gravity
            particle.velocity.x += this.config.gravity.x * deltaTime;
            particle.velocity.y += this.config.gravity.y * deltaTime;
            particle.velocity.z += this.config.gravity.z * deltaTime;

            // Update position
            particle.position.x += particle.velocity.x * deltaTime;
            particle.position.y += particle.velocity.y * deltaTime;
            particle.position.z += particle.velocity.z * deltaTime;

            // Update lifetime
            particle.lifetime -= deltaTime;
            if (particle.lifetime <= 0) {
                particle.active = false;
                continue;
            }

            // Interpolate color
            const t = 1 - (particle.lifetime / particle.maxLifetime);
            particle.color[0] = this.config.color.start[0] + (this.config.color.end[0] - this.config.color.start[0]) * t;
            particle.color[1] = this.config.color.start[1] + (this.config.color.end[1] - this.config.color.start[1]) * t;
            particle.color[2] = this.config.color.start[2] + (this.config.color.end[2] - this.config.color.start[2]) * t;

            // Fade out
            if (this.config.fadeOut) {
                particle.alpha = particle.lifetime / particle.maxLifetime;
            }

            // Shrink over lifetime
            particle.size *= 0.99;
        }
    }

    getPosition(): Vec3[] {
        return this.particles
            .filter(p => p.active)
            .map(p => p.position);
    }

    getColors(): Float32Array[] {
        return this.particles
            .filter(p => p.active)
            .map(p => p.color);
    }

    getSizes(): number[] {
        return this.particles
            .filter(p => p.active)
            .map(p => p.size);
    }

    getActiveCount(): number {
        return this.particles.filter(p => p.active).length;
    }

    setParentPosition(pos: Vec3): void {
        this.parentPosition = pos;
    }

    setActive(active: boolean): void {
        this.active = active;
    }

    reset(): void {
        for (const particle of this.particles) {
            particle.active = false;
        }
    }
}

export class ParticleSystem {
    private emitters: ParticleEmitter[] = [];

    constructor() {}

    addEmitter(config: Partial<ParticleConfig>): ParticleEmitter {
        const emitter = new ParticleEmitter(config);
        this.emitters.push(emitter);
        return emitter;
    }

    removeEmitter(emitter: ParticleEmitter): void {
        const index = this.emitters.indexOf(emitter);
        if (index >= 0) {
            this.emitters.splice(index, 1);
        }
    }

    update(deltaTime: number): void {
        for (const emitter of this.emitters) {
            emitter.update(deltaTime);
        }
    }

    getEmitters(): ParticleEmitter[] {
        return this.emitters;
    }

    getTotalActiveParticles(): number {
        return this.emitters.reduce((sum, e) => sum + e.getActiveCount(), 0);
    }

    reset(): void {
        for (const emitter of this.emitters) {
            emitter.reset();
        }
    }
}

export class ParticlePresets {
    static fire(position: Vec3 = new Vec3()): ParticleEmitter {
        return new ParticleEmitter({
            position,
            count: 200,
            lifetime: 1.5,
            speed: { min: 2, max: 4 },
            size: { min: 0.2, max: 0.6 },
            color: {
                start: new Float32Array([1, 0.8, 0.2]),
                end: new Float32Array([1, 0.1, 0])
            },
            gravity: new Vec3(0, 2, 0),
            emissionRate: 100,
            spread: 0.5,
            shape: 'cone',
            additive: true,
            fadeOut: true
        });
    }

    static smoke(position: Vec3 = new Vec3()): ParticleEmitter {
        return new ParticleEmitter({
            position,
            count: 100,
            lifetime: 3,
            speed: { min: 0.5, max: 2 },
            size: { min: 0.3, max: 1 },
            color: {
                start: new Float32Array([0.5, 0.5, 0.5]),
                end: new Float32Array([0.3, 0.3, 0.3])
            },
            gravity: new Vec3(0, 1, 0),
            emissionRate: 30,
            spread: 0.3,
            shape: 'cone',
            additive: false,
            fadeOut: true
        });
    }

    static spark(position: Vec3 = new Vec3()): ParticleEmitter {
        return new ParticleEmitter({
            position,
            count: 50,
            lifetime: 0.5,
            speed: { min: 5, max: 10 },
            size: { min: 0.05, max: 0.15 },
            color: {
                start: new Float32Array([1, 1, 0.8]),
                end: new Float32Array([1, 0.5, 0])
            },
            gravity: new Vec3(0, -10, 0),
            emissionRate: 200,
            spread: Math.PI * 2,
            shape: 'sphere',
            additive: true,
            fadeOut: true
        });
    }

    static snow(position: Vec3 = new Vec3(), radius: number = 10): ParticleEmitter {
        return new ParticleEmitter({
            position: new Vec3(position.x, position.y + 10, position.z),
            count: 500,
            lifetime: 10,
            speed: { min: 0.1, max: 0.5 },
            size: { min: 0.05, max: 0.15 },
            color: {
                start: new Float32Array([1, 1, 1]),
                end: new Float32Array([0.9, 0.95, 1])
            },
            gravity: new Vec3(0, -1, 0),
            emissionRate: 50,
            spread: radius,
            shape: 'box',
            shapeSize: new Vec3(radius, 0, radius),
            additive: false,
            fadeOut: false
        });
    }

    static fountain(position: Vec3 = new Vec3()): ParticleEmitter {
        return new ParticleEmitter({
            position,
            count: 300,
            lifetime: 2,
            speed: { min: 5, max: 8 },
            size: { min: 0.05, max: 0.1 },
            color: {
                start: new Float32Array([0.3, 0.6, 1]),
                end: new Float32Array([0.1, 0.3, 0.8])
            },
            gravity: new Vec3(0, -9.8, 0),
            emissionRate: 150,
            spread: 0.2,
            shape: 'cone',
            additive: true,
            fadeOut: true
        });
    }
}
