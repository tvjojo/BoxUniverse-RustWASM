/**
 * InputManager: Handles keyboard, mouse, and touch input
 */

/**
 * Input event types
 */
export type InputEventType = 'keydown' | 'keyup' | 'mousedown' | 'mouseup' | 'mousemove' | 'wheel' | 'touchstart' | 'touchend' | 'touchmove';

/**
 * Input event callback
 */
export type InputCallback = (event: any) => void;

/**
 * InputManager class for handling user input
 */
export class InputManager {
  private canvas: HTMLCanvasElement;
  private keyboardState: Map<string, boolean> = new Map();
  private mouseState: {
    x: number;
    y: number;
    deltaX: number;
    deltaY: number;
    buttons: boolean[];
    locked: boolean;
  } = {
    x: 0,
    y: 0,
    deltaX: 0,
    deltaY: 0,
    buttons: [false, false, false],
    locked: false,
  };
  private touchState: Map<number, { x: number; y: number }> = new Map();
  private eventListeners: Map<InputEventType, InputCallback[]> = new Map();
  private boundHandlers: Map<string, EventListener> = new Map();

  /**
   * Create a new InputManager
   *
   * @param canvas - Canvas element to capture input from
   */
  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.setupEventListeners();
  }

  /**
   * Set up event listeners
   */
  private setupEventListeners(): void {
    // Keyboard events
    this.addHandler('keydown', this.handleKeyDown.bind(this));
    this.addHandler('keyup', this.handleKeyUp.bind(this));

    // Mouse events
    this.addHandler('mousedown', this.handleMouseDown.bind(this));
    this.addHandler('mouseup', this.handleMouseUp.bind(this));
    this.addHandler('mousemove', this.handleMouseMove.bind(this));
    this.addHandler('wheel', this.handleWheel.bind(this));

    // Touch events
    this.addHandler('touchstart', this.handleTouchStart.bind(this));
    this.addHandler('touchend', this.handleTouchEnd.bind(this));
    this.addHandler('touchmove', this.handleTouchMove.bind(this));

    // Pointer lock events
    document.addEventListener('pointerlockchange', this.handlePointerLockChange.bind(this));
  }

  /**
   * Handle key down event
   *
   * @param event - Keyboard event
   */
  private handleKeyDown(event: KeyboardEvent): void {
    this.keyboardState.set(event.code, true);
    this.notifyListeners('keydown', event);
  }

  /**
   * Handle key up event
   *
   * @param event - Keyboard event
   */
  private handleKeyUp(event: KeyboardEvent): void {
    this.keyboardState.set(event.code, false);
    this.notifyListeners('keyup', event);
  }

  /**
   * Handle mouse down event
   *
   * @param event - Mouse event
   */
  private handleMouseDown(event: MouseEvent): void {
    this.mouseState.buttons[event.button] = true;
    this.notifyListeners('mousedown', event);
  }

  /**
   * Handle mouse up event
   *
   * @param event - Mouse event
   */
  private handleMouseUp(event: MouseEvent): void {
    this.mouseState.buttons[event.button] = false;
    this.notifyListeners('mouseup', event);
  }

  /**
   * Handle mouse move event
   *
   * @param event - Mouse event
   */
  private handleMouseMove(event: MouseEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    this.mouseState.x = event.clientX - rect.left;
    this.mouseState.y = event.clientY - rect.top;
    this.mouseState.deltaX = event.movementX;
    this.mouseState.deltaY = event.movementY;
    this.notifyListeners('mousemove', event);
  }

  /**
   * Handle wheel event
   *
   * @param event - Wheel event
   */
  private handleWheel(event: WheelEvent): void {
    this.notifyListeners('wheel', event);
  }

  /**
   * Handle touch start event
   *
   * @param event - Touch event
   */
  private handleTouchStart(event: TouchEvent): void {
    for (let i = 0; i < event.touches.length; i++) {
      const touch = event.touches[i];
      this.touchState.set(touch.identifier, {
        x: touch.clientX,
        y: touch.clientY,
      });
    }
    this.notifyListeners('touchstart', event);
  }

  /**
   * Handle touch end event
   *
   * @param event - Touch event
   */
  private handleTouchEnd(event: TouchEvent): void {
    for (let i = 0; i < event.changedTouches.length; i++) {
      const touch = event.changedTouches[i];
      this.touchState.delete(touch.identifier);
    }
    this.notifyListeners('touchend', event);
  }

  /**
   * Handle touch move event
   *
   * @param event - Touch event
   */
  private handleTouchMove(event: TouchEvent): void {
    for (let i = 0; i < event.touches.length; i++) {
      const touch = event.touches[i];
      this.touchState.set(touch.identifier, {
        x: touch.clientX,
        y: touch.clientY,
      });
    }
    this.notifyListeners('touchmove', event);
  }

  /**
   * Handle pointer lock change
   */
  private handlePointerLockChange(): void {
    this.mouseState.locked = document.pointerLockElement === this.canvas;
  }

  /**
   * Get DOM event name for input event type
   *
   * @param type - Input event type
   * @returns DOM event name
   */
  private getDOMEvent(type: InputEventType): string | null {
    switch (type) {
      case 'keydown':
      case 'keyup':
        return type;
      case 'mousedown':
      case 'mouseup':
      case 'mousemove':
      case 'wheel':
        return type;
      case 'touchstart':
      case 'touchend':
      case 'touchmove':
        return type;
      default:
        return null;
    }
  }

  /**
   * Add event handler
   *
   * @param type - Event type
   * @param handler - Event handler
   */
  addHandler(type: InputEventType, handler: InputCallback): void {
    if (!this.eventListeners.has(type)) {
      this.eventListeners.set(type, []);
    }
    this.eventListeners.get(type)!.push(handler);

    // Add DOM event listener if not already added
    const domEvent = this.getDOMEvent(type);
    if (domEvent && !this.boundHandlers.has(type)) {
      const boundHandler = (e: Event) => this.notifyListeners(type as InputEventType, e);
      this.canvas.addEventListener(domEvent, boundHandler);
      this.boundHandlers.set(type, boundHandler);
    }
  }

  /**
   * Remove event handler
   *
   * @param type - Event type
   * @param handler - Event handler to remove
   */
  removeHandler(type: InputEventType, handler: InputCallback): void {
    const handlers = this.eventListeners.get(type);
    if (handlers) {
      const index = handlers.indexOf(handler);
      if (index !== -1) {
        handlers.splice(index, 1);
      }
    }
  }

  /**
   * Notify all listeners of an event
   *
   * @param type - Event type
   * @param event - Event object
   */
  private notifyListeners(type: InputEventType, event: any): void {
    const handlers = this.eventListeners.get(type);
    if (handlers) {
      for (const handler of handlers) {
        handler(event);
      }
    }
  }

  /**
   * Check if a key is pressed
   *
   * @param code - Key code (e.g., 'KeyA', 'Space', 'ArrowLeft')
   * @returns True if key is pressed
   */
  isKeyPressed(code: string): boolean {
    return this.keyboardState.get(code) || false;
  }

  /**
   * Check if a mouse button is pressed
   *
   * @param button - Button index (0 = left, 1 = middle, 2 = right)
   * @returns True if button is pressed
   */
  isMouseButtonPressed(button: number = 0): boolean {
    return this.mouseState.buttons[button] || false;
  }

  /**
   * Get mouse position
   *
   * @returns Mouse position {x, y}
   */
  getMousePosition(): { x: number; y: number } {
    return { x: this.mouseState.x, y: this.mouseState.y };
  }

  /**
   * Get mouse delta (for pointer lock)
   *
   * @returns Mouse delta {deltaX, deltaY}
   */
  getMouseDelta(): { deltaX: number; deltaY: number } {
    return { deltaX: this.mouseState.deltaX, deltaY: this.mouseState.deltaY };
  }

  /**
   * Check if pointer is locked
   *
   * @returns True if pointer is locked
   */
  isPointerLocked(): boolean {
    return this.mouseState.locked;
  }

  /**
   * Request pointer lock
   */
  requestPointerLock(): void {
    this.canvas.requestPointerLock();
  }

  /**
   * Exit pointer lock
   */
  exitPointerLock(): void {
    document.exitPointerLock();
  }

  /**
   * Get touch positions
   *
   * @returns Map of touch identifiers to positions
   */
  getTouchPositions(): Map<number, { x: number; y: number }> {
    return new Map(this.touchState);
  }

  /**
   * Get touch position by identifier
   *
   * @param identifier - Touch identifier
   * @returns Touch position or null
   */
  getTouchPosition(identifier: number): { x: number; y: number } | null {
    return this.touchState.get(identifier) || null;
  }

  /**
   * Get number of active touches
   *
   * @returns Number of touches
   */
  getTouchCount(): number {
    return this.touchState.size;
  }

  /**
   * Reset input state
   */
  reset(): void {
    this.keyboardState.clear();
    this.mouseState.buttons = [false, false, false];
    this.mouseState.deltaX = 0;
    this.mouseState.deltaY = 0;
    this.touchState.clear();
  }

  /**
   * Destroy the input manager
   */
  destroy(): void {
    // Remove DOM event listeners
    this.boundHandlers.forEach((handler, type) => {
      const domEvent = this.getDOMEvent(type as InputEventType);
      if (domEvent) {
        this.canvas.removeEventListener(domEvent, handler);
      }
    });
    this.boundHandlers.clear();
    this.eventListeners.clear();
    this.keyboardState.clear();
    this.touchState.clear();
  }
}
