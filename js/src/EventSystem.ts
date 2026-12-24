/**
 * Event System - Mouse/touch interaction for meshes
 */

import { Vec3 } from './math/Vec3.js';
import { Raycaster, RaycastResult } from './Raycaster.js';

export type EventType = 'click' | 'mousedown' | 'mouseup' | 'mousemove' | 'hover' | 'drag';

export interface EventData {
    type: EventType;
    mesh: any;
    point: Vec3;
    distance: number;
    originalEvent: MouseEvent | TouchEvent;
    deltaX?: number;
    deltaY?: number;
}

type EventCallback = (data: EventData) => void;

interface MeshEventHandler {
    mesh: any;
    eventType: EventType;
    callback: EventCallback;
}

export class EventSystem {
    private canvas: HTMLCanvasElement;
    private camera: any;
    private raycaster: Raycaster;
    private handlers: MeshEventHandler[] = [];
    private meshes: Map<string, any> = new Map();
    private hoveredMesh: any = null;
    private isDragging: boolean = false;
    private lastMousePos: { x: number; y: number } = { x: 0, y: 0 };
    private enabled: boolean = true;

    constructor(canvas: HTMLCanvasElement, camera: any) {
        this.canvas = canvas;
        this.camera = camera;
        this.raycaster = new Raycaster();
        
        this.setupListeners();
    }

    private setupListeners(): void {
        // Mouse events
        this.canvas.addEventListener('click', (e) => this.handleEvent('click', e));
        this.canvas.addEventListener('mousedown', (e) => this.handleEvent('mousedown', e));
        this.canvas.addEventListener('mouseup', (e) => this.handleEvent('mouseup', e));
        this.canvas.addEventListener('mousemove', (e) => this.handleEvent('mousemove', e));
        
        // Touch events
        this.canvas.addEventListener('touchstart', (e) => {
            e.preventDefault();
            if (e.touches.length > 0) {
                this.handleEvent('mousedown', e);
            }
        });
        this.canvas.addEventListener('touchend', (e) => {
            e.preventDefault();
            this.handleEvent('mouseup', e);
        });
        this.canvas.addEventListener('touchmove', (e) => {
            e.preventDefault();
            if (e.touches.length > 0) {
                this.handleEvent('mousemove', e);
            }
        });
    }

    private handleEvent(type: EventType, originalEvent: MouseEvent | TouchEvent): void {
        if (!this.enabled) return;
        
        let clientX: number, clientY: number;
        
        if ('touches' in originalEvent) {
            if (originalEvent.touches.length === 0 && type !== 'mouseup') return;
            const touch = type === 'mouseup' 
                ? (originalEvent.changedTouches[0])
                : originalEvent.touches[0];
            clientX = touch.clientX;
            clientY = touch.clientY;
        } else {
            clientX = (originalEvent as MouseEvent).clientX;
            clientY = (originalEvent as MouseEvent).clientY;
        }
        
        // Update raycaster
        this.raycaster.setFromCamera(clientX, clientY, this.camera, this.canvas);
        
        // Get all meshes as array
        const meshArray = Array.from(this.meshes.values());
        
        // Find intersection
        const intersection = this.raycaster.intersectClosest(meshArray);
        
        // Calculate delta for drag
        const deltaX = clientX - this.lastMousePos.x;
        const deltaY = clientY - this.lastMousePos.y;
        
        if (type === 'mousemove') {
            // Handle hover
            if (intersection) {
                if (this.hoveredMesh !== intersection.mesh) {
                    // New hover
                    if (this.hoveredMesh) {
                        this.triggerEvent('hover', this.hoveredMesh, intersection.point, intersection.distance, originalEvent);
                    }
                    this.hoveredMesh = intersection.mesh;
                    this.triggerEvent('hover', intersection.mesh, intersection.point, intersection.distance, originalEvent);
                }
            } else if (this.hoveredMesh) {
                // Lost hover
                this.triggerEvent('hover', this.hoveredMesh, new Vec3(), 0, originalEvent);
                this.hoveredMesh = null;
            }
        }
        
        // Handle drag
        if (type === 'mousedown') {
            this.isDragging = true;
        } else if (type === 'mouseup') {
            this.isDragging = false;
        }
        
        if (this.isDragging && type === 'mousemove' && this.hoveredMesh) {
            this.triggerEvent('drag', this.hoveredMesh, intersection?.point || new Vec3(), 
                intersection?.distance || 0, originalEvent, deltaX, deltaY);
        }
        
        // Trigger event on intersected mesh
        if (intersection) {
            this.triggerEvent(type, intersection.mesh, intersection.point, intersection.distance, originalEvent);
        }
        
        this.lastMousePos = { x: clientX, y: clientY };
    }

    private triggerEvent(
        type: EventType, 
        mesh: any, 
        point: Vec3, 
        distance: number, 
        originalEvent: MouseEvent | TouchEvent,
        deltaX?: number,
        deltaY?: number
    ): void {
        const data: EventData = {
            type,
            mesh,
            point,
            distance,
            originalEvent,
            deltaX,
            deltaY
        };
        
        for (const handler of this.handlers) {
            if (handler.mesh === mesh && handler.eventType === type) {
                handler.callback(data);
            }
        }
        
        // Also trigger on mesh if it has event handlers
        if (mesh.dispatchEvent) {
            mesh.dispatchEvent(type, data);
        }
    }

    /**
     * Register a mesh for event handling
     */
    registerMesh(id: string, mesh: any): void {
        this.meshes.set(id, mesh);
    }

    /**
     * Unregister a mesh
     */
    unregisterMesh(id: string): void {
        this.meshes.delete(id);
    }

    /**
     * Add event listener to a mesh
     */
    on(mesh: any, eventType: EventType, callback: EventCallback): () => void {
        const handler: MeshEventHandler = { mesh, eventType, callback };
        this.handlers.push(handler);
        
        // Return unsubscribe function
        return () => {
            const index = this.handlers.indexOf(handler);
            if (index >= 0) {
                this.handlers.splice(index, 1);
            }
        };
    }

    /**
     * Remove all handlers for a mesh
     */
    off(mesh: any): void {
        this.handlers = this.handlers.filter(h => h.mesh !== mesh);
    }

    /**
     * Update camera reference
     */
    setCamera(camera: any): void {
        this.camera = camera;
    }

    /**
     * Enable/disable event system
     */
    setEnabled(enabled: boolean): void {
        this.enabled = enabled;
    }

    isEnabled(): boolean {
        return this.enabled;
    }

    /**
     * Get currently hovered mesh
     */
    getHoveredMesh(): any {
        return this.hoveredMesh;
    }
}

/**
 * Add event capabilities to any object
 */
export class EventMixin {
    private eventHandlers: Map<EventType, EventCallback[]> = new Map();

    addEventListener(type: EventType, callback: EventCallback): () => void {
        if (!this.eventHandlers.has(type)) {
            this.eventHandlers.set(type, []);
        }
        this.eventHandlers.get(type)!.push(callback);
        
        return () => {
            const handlers = this.eventHandlers.get(type);
            if (handlers) {
                const index = handlers.indexOf(callback);
                if (index >= 0) handlers.splice(index, 1);
            }
        };
    }

    removeEventListener(type: EventType, callback: EventCallback): void {
        const handlers = this.eventHandlers.get(type);
        if (handlers) {
            const index = handlers.indexOf(callback);
            if (index >= 0) handlers.splice(index, 1);
        }
    }

    dispatchEvent(type: EventType, data: EventData): void {
        const handlers = this.eventHandlers.get(type);
        if (handlers) {
            for (const callback of handlers) {
                callback(data);
            }
        }
    }

    removeAllListeners(): void {
        this.eventHandlers.clear();
    }
}
