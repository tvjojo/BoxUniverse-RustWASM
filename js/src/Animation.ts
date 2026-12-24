/**
 * Animation System - Tween and Keyframe animations
 */

import { Vec3 } from './math/Vec3.js';
import { Mat4 } from './math/Mat4.js';

export type EasingFunction = (t: number) => number;

export const Easing = {
    linear: (t: number) => t,
    
    easeInQuad: (t: number) => t * t,
    easeOutQuad: (t: number) => t * (2 - t),
    easeInOutQuad: (t: number) => t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t,
    
    easeInCubic: (t: number) => t * t * t,
    easeOutCubic: (t: number) => (--t) * t * t + 1,
    easeInOutCubic: (t: number) => t < 0.5 ? 4 * t * t * t : (t - 1) * (2 * t - 2) * (2 * t - 2) + 1,
    
    easeInExpo: (t: number) => t === 0 ? 0 : Math.pow(2, 10 * (t - 1)),
    easeOutExpo: (t: number) => t === 1 ? 1 : 1 - Math.pow(2, -10 * t),
    easeInOutExpo: (t: number) => {
        if (t === 0 || t === 1) return t;
        return t < 0.5 
            ? Math.pow(2, 20 * t - 10) / 2
            : (2 - Math.pow(2, -20 * t + 10)) / 2;
    },
    
    easeInElastic: (t: number) => {
        if (t === 0 || t === 1) return t;
        return -Math.pow(2, 10 * (t - 1)) * Math.sin((t - 1.1) * 5 * Math.PI);
    },
    easeOutElastic: (t: number) => {
        if (t === 0 || t === 1) return t;
        return Math.pow(2, -10 * t) * Math.sin((t - 0.1) * 5 * Math.PI) + 1;
    },
    
    easeInBack: (t: number) => t * t * (2.70158 * t - 1.70158),
    easeOutBack: (t: number) => {
        const s = 1.70158;
        return (t = t - 1) * t * ((s + 1) * t + s) + 1;
    },
    
    bounce: (t: number) => {
        if (t < 1/2.75) return 7.5625 * t * t;
        if (t < 2/2.75) return 7.5625 * (t -= 1.5/2.75) * t + 0.75;
        if (t < 2.5/2.75) return 7.5625 * (t -= 2.25/2.75) * t + 0.9375;
        return 7.5625 * (t -= 2.625/2.75) * t + 0.984375;
    }
};

interface TweenState {
    target: any;
    property: string;
    from: number | Vec3;
    to: number | Vec3;
    current: number | Vec3;
    duration: number;
    elapsed: number;
    easing: EasingFunction;
    onComplete?: () => void;
    onUpdate?: (value: any) => void;
    delay: number;
    repeat: number;
    yoyo: boolean;
    isVec3: boolean;
}

export class TweenManager {
    private tweens: TweenState[] = [];
    
    /**
     * Create a tween animation
     */
    to(target: any, props: {
        position?: { x: number; y: number; z: number } | Vec3;
        rotation?: { x: number; y: number; z: number } | Vec3;
        scale?: { x: number; y: number; z: number } | Vec3;
        [key: string]: any;
    }, duration: number, options: {
        easing?: EasingFunction;
        delay?: number;
        repeat?: number;
        yoyo?: boolean;
        onComplete?: () => void;
        onUpdate?: (value: any) => void;
    } = {}): TweenController {
        const controller = new TweenController();
        
        for (const [key, value] of Object.entries(props)) {
            const isVec3 = value instanceof Vec3 || 
                          (typeof value === 'object' && 'x' in value && 'y' in value && 'z' in value);
            
            let from: any;
            if (isVec3) {
                const current = target.getPosition ? target.getPosition() : target[key];
                from = current ? { x: current.x, y: current.y, z: current.z } : { x: 0, y: 0, z: 0 };
            } else {
                from = target[key];
            }
            
            this.tweens.push({
                target,
                property: key,
                from,
                to: value as any,
                current: from,
                duration,
                elapsed: 0,
                easing: options.easing || Easing.linear,
                onComplete: options.onComplete,
                onUpdate: options.onUpdate,
                delay: options.delay || 0,
                repeat: options.repeat ?? 0,
                yoyo: options.yoyo || false,
                isVec3
            });
            
            controller.addTween(this.tweens[this.tweens.length - 1]);
        }
        
        return controller;
    }
    
    /**
     * Create a delay
     */
    delay(duration: number): TweenController {
        const controller = new TweenController();
        const fakeTween: TweenState = {
            target: {},
            property: '',
            from: 0,
            to: 0,
            current: 0,
            duration,
            elapsed: 0,
            easing: Easing.linear,
            delay: 0,
            repeat: 0,
            yoyo: false,
            isVec3: false
        };
        this.tweens.push(fakeTween);
        controller.addTween(fakeTween);
        return controller;
    }
    
    /**
     * Update all tweens
     */
    update(deltaTime: number): void {
        for (let i = this.tweens.length - 1; i >= 0; i--) {
            const tween = this.tweens[i];
            
            if (tween.delay > 0) {
                tween.delay -= deltaTime;
                continue;
            }
            
            tween.elapsed += deltaTime;
            let progress = Math.min(tween.elapsed / tween.duration, 1);
            
            // Apply easing
            const easedProgress = tween.easing(progress);
            
            if (tween.isVec3) {
                const from = tween.from as any;
                const to = tween.to as any;
                const current = new Vec3(
                    from.x + (to.x - from.x) * easedProgress,
                    from.y + (to.y - from.y) * easedProgress,
                    from.z + (to.z - from.z) * easedProgress
                );
                tween.current = current;
                
                // Apply to target
                if (tween.target.setPosition) {
                    tween.target.setPosition(current.x, current.y, current.z);
                }
            } else {
                const from = tween.from as number;
                const to = tween.to as number;
                const current = from + (to - from) * easedProgress;
                tween.current = current;
                tween.target[tween.property] = current;
            }
            
            if (tween.onUpdate) {
                tween.onUpdate(tween.current);
            }
            
            // Complete
            if (progress >= 1) {
                if (tween.yoyo && tween.repeat !== 0) {
                    // Swap from/to
                    const temp = tween.from;
                    tween.from = tween.to;
                    tween.to = temp;
                    tween.elapsed = 0;
                    tween.repeat--;
                } else if (tween.repeat > 0) {
                    tween.elapsed = 0;
                    tween.repeat--;
                } else {
                    if (tween.onComplete) tween.onComplete();
                    this.tweens.splice(i, 1);
                }
            }
        }
    }
    
    /**
     * Kill all tweens on a target
     */
    killTweensOf(target: any): void {
        this.tweens = this.tweens.filter(t => t.target !== target);
    }
    
    /**
     * Kill all tweens
     */
    killAll(): void {
        this.tweens = [];
    }
    
    /**
     * Get active tween count
     */
    get activeCount(): number {
        return this.tweens.length;
    }
}

export class TweenController {
    private tweens: TweenState[] = [];
    private _onComplete?: () => void;
    
    addTween(tween: TweenState): void {
        this.tweens.push(tween);
    }
    
    onComplete(callback: () => void): this {
        this._onComplete = callback;
        // Set completion for all tweens
        this.tweens.forEach(t => {
            const originalComplete = t.onComplete;
            t.onComplete = () => {
                if (originalComplete) originalComplete();
                if (this._onComplete) this._onComplete();
            };
        });
        return this;
    }
}

/**
 * Keyframe Animation Clip
 */
export interface Keyframe {
    time: number;
    position?: { x: number; y: number; z: number };
    rotation?: { x: number; y: number; z: number };
    scale?: { x: number; y: number; z: number };
}

export class AnimationClip {
    name: string;
    duration: number;
    keyframes: Keyframe[];
    
    constructor(name: string, keyframes: Keyframe[]) {
        this.name = name;
        this.keyframes = keyframes.sort((a, b) => a.time - b.time);
        this.duration = this.keyframes[this.keyframes.length - 1].time;
    }
    
    /**
     * Get interpolated values at a given time
     */
    getAt(time: number): { position?: Vec3; rotation?: Vec3; scale?: Vec3 } {
        const result: any = {};
        
        // Find surrounding keyframes
        let k1 = this.keyframes[0];
        let k2 = this.keyframes[this.keyframes.length - 1];
        
        for (let i = 0; i < this.keyframes.length - 1; i++) {
            if (time >= this.keyframes[i].time && time <= this.keyframes[i + 1].time) {
                k1 = this.keyframes[i];
                k2 = this.keyframes[i + 1];
                break;
            }
        }
        
        // Interpolation factor
        const t = k1.time === k2.time ? 0 : (time - k1.time) / (k2.time - k1.time);
        
        // Interpolate properties
        if (k1.position && k2.position) {
            result.position = new Vec3(
                k1.position.x + (k2.position.x - k1.position.x) * t,
                k1.position.y + (k2.position.y - k1.position.y) * t,
                k1.position.z + (k2.position.z - k1.position.z) * t
            );
        }
        
        if (k1.rotation && k2.rotation) {
            result.rotation = new Vec3(
                k1.rotation.x + (k2.rotation.x - k1.rotation.x) * t,
                k1.rotation.y + (k2.rotation.y - k1.rotation.y) * t,
                k1.rotation.z + (k2.rotation.z - k1.rotation.z) * t
            );
        }
        
        if (k1.scale && k2.scale) {
            result.scale = new Vec3(
                k1.scale.x + (k2.scale.x - k1.scale.x) * t,
                k1.scale.y + (k2.scale.y - k1.scale.y) * t,
                k1.scale.z + (k2.scale.z - k1.scale.z) * t
            );
        }
        
        return result;
    }
}

/**
 * Animation Mixer - plays animation clips on a target
 */
export class AnimationMixer {
    private clips: Map<string, AnimationClip> = new Map();
    private target: any;
    private currentClip: AnimationClip | null = null;
    private currentTime: number = 0;
    private speed: number = 1;
    private loop: boolean = true;
    private onComplete?: () => void;
    
    constructor(target: any) {
        this.target = target;
    }
    
    addClip(clip: AnimationClip): this {
        this.clips.set(clip.name, clip);
        return this;
    }
    
    play(clipName: string, loop: boolean = true): this {
        const clip = this.clips.get(clipName);
        if (clip) {
            this.currentClip = clip;
            this.currentTime = 0;
            this.loop = loop;
        }
        return this;
    }
    
    stop(): this {
        this.currentClip = null;
        return this;
    }
    
    setSpeed(speed: number): this {
        this.speed = speed;
        return this;
    }
    
    update(deltaTime: number): void {
        if (!this.currentClip) return;
        
        this.currentTime += deltaTime * this.speed;
        
        if (this.currentTime >= this.currentClip.duration) {
            if (this.loop) {
                this.currentTime = this.currentTime % this.currentClip.duration;
            } else {
                if (this.onComplete) this.onComplete();
                this.currentClip = null;
                return;
            }
        }
        
        const values = this.currentClip.getAt(this.currentTime);
        
        if (values.position && this.target.setPosition) {
            this.target.setPosition(values.position.x, values.position.y, values.position.z);
        }
        if (values.rotation && this.target.setRotation) {
            this.target.setRotation(values.rotation.x, values.rotation.y, values.rotation.z);
        }
        if (values.scale && this.target.setScale) {
            this.target.setScale(values.scale.x, values.scale.y, values.scale.z);
        }
    }
}
