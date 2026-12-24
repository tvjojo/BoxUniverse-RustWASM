/**
 * Scene: Manages 3D objects, lights, and cameras
 */

import { Camera } from './Camera.js';
import { Light } from './Light.js';
import { Mesh } from './Mesh.js';
import { Renderer } from './Renderer.js';
import { WebGLRenderer } from './WebGLRenderer.js';
import { SceneNode } from './SceneNode.js';
import { Geometry } from './Geometry.js';
import { Material } from './Material.js';

let sharedDefaultBox: Geometry | null = null;
function defaultBoxGeometry(): Geometry {
  if (!sharedDefaultBox) sharedDefaultBox = Geometry.box(1, 1, 1);
  return sharedDefaultBox;
}

/**
 * Scene class for managing 3D objects
 */
export class Scene {
  private name: string;
  private cameras: Map<string, Camera> = new Map();
  private lights: Map<string, Light> = new Map();
  private meshes: Map<string, Mesh> = new Map();
  private activeCamera: Camera | null = null;
  private rootNode: SceneNode;

  /**
   * Create a new Scene
   *
   * @param name - Scene name
   */
  constructor(name: string) {
    this.name = name;
    this.rootNode = new SceneNode('root');
  }

  /**
   * Get the scene name
   */
  getName(): string {
    return this.name;
  }

  /**
   * Get root scene node
   *
   * @returns Root scene node
   */
  getRootNode(): SceneNode {
    return this.rootNode;
  }

  /**
   * Create a camera
   *
   * @param name - Camera name
   * @returns The created camera
   */
  createCamera(name: string = 'main'): Camera {
    const camera = new Camera(name);
    this.cameras.set(name, camera);

    if (!this.activeCamera) {
      this.activeCamera = camera;
    }

    return camera;
  }

  /**
   * Get a camera by name
   *
   * @param name - Camera name
   * @returns The camera, or null if not found
   */
  getCamera(name: string): Camera | null {
    return this.cameras.get(name) || null;
  }

  /**
   * Set the active camera
   *
   * @param name - Camera name
   */
  setActiveCamera(name: string): void {
    const camera = this.cameras.get(name);
    if (!camera) {
      throw new Error(`Camera '${name}' not found`);
    }
    this.activeCamera = camera;
  }

  /**
   * Get the active camera
   */
  getActiveCamera(): Camera | null {
    return this.activeCamera;
  }

  /**
   * Get the camera (alias for getActiveCamera)
   */
  getCamera_(): Camera | null {
    return this.activeCamera;
  }

  /**
   * Create a light
   *
   * @param name - Light name
   * @param type - Light type ('directional', 'point', 'spot')
   * @returns The created light
   */
  createLight(name: string, type: 'directional' | 'point' | 'spot' = 'directional'): Light {
    const light = new Light(name, type);
    this.lights.set(name, light);
    return light;
  }

  /**
   * Get a light by name
   *
   * @param name - Light name
   * @returns The light, or null if not found
   */
  getLight(name: string): Light | null {
    return this.lights.get(name) || null;
  }

  /**
   * Get all lights
   *
   * @returns Array of lights
   */
  getLights(): Light[] {
    return Array.from(this.lights.values());
  }

  /**
   * Create a new mesh
   *
   * @param name - Mesh name
   * @returns The created mesh
   */
  createMesh(name: string): Mesh {
    const mesh = new Mesh(name);
    
    // Auto-create shared default box geometry
    mesh.setGeometry(defaultBoxGeometry());
    
    this.meshes.set(name, mesh);
    return mesh;
  }

  /**
   * Get a mesh by name
   *
   * @param name - Mesh name
   * @returns The mesh, or null if not found
   */
  getMesh(name: string): Mesh | null {
    return this.meshes.get(name) || null;
  }

  /**
   * Get all meshes
   *
   * @returns Array of meshes
   */
  getMeshes(): Mesh[] {
    return Array.from(this.meshes.values());
  }

  /**
   * Remove a mesh from the scene
   *
   * @param name - Mesh name
   */
  removeMesh(name: string): void {
    const mesh = this.meshes.get(name);
    if (mesh) {
      mesh.destroy();
      this.meshes.delete(name);
    }
  }

  /**
   * Create a scene node
   *
   * @param name - Node name
   * @returns The created node
   */
  createNode(name: string): SceneNode {
    const node = new SceneNode(name);
    this.rootNode.addChild(node);
    return node;
  }

  /**
   * Find a node by name
   *
   * @param name - Node name
   * @returns Found node or null
   */
  findNode(name: string): SceneNode | null {
    return this.rootNode.find(name);
  }

  /**
   * Remove a node
   *
   * @param name - Node name
   */
  removeNode(name: string): void {
    this.rootNode.removeChild(name);
  }

  /**
   * Render the scene using Canvas 2D renderer
   *
   * @param renderer - The renderer to use
   */
  render(renderer: Renderer): void {
    // Render all meshes
    for (const mesh of this.meshes.values()) {
      mesh.render(renderer);
    }
  }

  /**
   * Render the scene using WebGL
   *
   * @param renderer - The WebGL renderer to use
   */
  renderWebGL(renderer: WebGLRenderer): void {
    // Depth pre-pass for the directional light shadow map.
    renderer.renderShadows(this.getMeshes());

    // Render all meshes using WebGL
    for (const mesh of this.meshes.values()) {
      if (!mesh.isVisible()) continue;
      
      // Get or create geometry
      let geometry = mesh.getGeometry();
      if (!geometry) {
        // Create shared default box geometry
        geometry = defaultBoxGeometry();
        mesh.setGeometry(geometry);
      }
      
      // Get or create material
      let material = mesh.getMaterial();
      if (!material) {
        material = new Material('default');
        mesh.setMaterial(material);
      }
      
      renderer.renderMesh(mesh);
    }
  }

  /**
   * Destroy the scene and release resources
   */
  destroy(): void {
    // Destroy all meshes
    for (const mesh of this.meshes.values()) {
      mesh.destroy();
    }
    this.meshes.clear();

    // Clear cameras and lights
    this.cameras.clear();
    this.lights.clear();
    this.activeCamera = null;

    // Destroy scene graph
    this.rootNode.destroy();
    this.rootNode = new SceneNode('root');
  }
}
