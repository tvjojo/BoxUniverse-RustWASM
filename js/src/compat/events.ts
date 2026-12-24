/**
 * three.js-style `EventDispatcher` (pure JS, no DOM coupling).
 *
 * `Object3D`, `Material`, `Texture` and `BufferGeometry` inherit from it, so
 * nodes and resources can listen to custom events exactly like three.js code
 * does. Listeners are invoked in registration order with `this` set to the
 * dispatcher; `event.target` is filled in when the caller did not set it.
 */

export type EventListener = (event: { type: string; [key: string]: unknown; target?: unknown }) => void;

export class EventDispatcher {
  private listeners: Record<string, EventListener[] | undefined> | null = null;

  /** Register `listener` for `type` (duplicates are ignored). */
  addEventListener(type: string, listener: EventListener): void {
    if (this.listeners === null) this.listeners = {};
    const list = this.listeners[type] ?? (this.listeners[type] = []);
    if (!list.includes(listener)) list.push(listener);
  }

  /** Remove a previously registered listener. */
  removeEventListener(type: string, listener: EventListener): void {
    const list = this.listeners?.[type];
    if (!list) return;
    const index = list.indexOf(listener);
    if (index !== -1) list.splice(index, 1);
  }

  /** Whether `listener` (or any listener when omitted) is registered. */
  hasEventListener(type: string, listener?: EventListener): boolean {
    const list = this.listeners?.[type];
    if (!list) return false;
    return listener === undefined ? list.length > 0 : list.includes(listener);
  }

  /** Dispatch an event object to every listener registered for `event.type`. */
  dispatchEvent(event: { type: string; [key: string]: unknown; target?: unknown }): void {
    const list = this.listeners?.[event.type];
    if (!list || list.length === 0) return;
    if (event.target === undefined) event.target = this;
    for (const listener of list.slice()) {
      listener.call(this, event);
    }
  }
}
