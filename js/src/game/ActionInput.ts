/**
 * Keyboard action map for games.
 *
 * Physical keys (`KeyboardEvent.code`, e.g. `KeyW`, `ArrowUp`, `Space`) are
 * mapped to named actions and axes. Edges (`pressed` / `released`) stay true
 * until `endFrame()` is called, so multiple fixed updates in one frame observe
 * the same press. Call `dispose()` to detach every listener.
 */

export interface KeyboardEventLike {
  code?: string;
  key?: string;
  repeat?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  preventDefault?: () => void;
}

export interface ActionInputTarget {
  addEventListener(type: string, listener: (event: KeyboardEventLike) => void, options?: unknown): void;
  removeEventListener(type: string, listener: (event: KeyboardEventLike) => void, options?: unknown): void;
}

export interface AxisBinding {
  negative: readonly string[];
  positive: readonly string[];
}

export interface ActionInputOptions {
  /** Event target; defaults to `window` when available, otherwise detached. */
  target?: ActionInputTarget | null;
  bindings?: Record<string, readonly string[]>;
  axes?: Record<string, AxisBinding>;
  /** Call `preventDefault()` on bound keys (default true). */
  preventDefault?: boolean;
}

function expandToken(token: string): string[] {
  const out = new Set<string>();
  if (!token) return [];
  out.add(token);
  out.add(token.toLowerCase());
  if (token.length === 1) {
    const upper = token.toUpperCase();
    out.add(`Key${upper}`);
    out.add(`key${upper.toLowerCase()}`);
  }
  if (/^Key[A-Z]$/.test(token)) {
    const letter = token.slice(3).toLowerCase();
    out.add(letter);
    out.add(letter.toUpperCase());
  }
  if (token === 'Space') out.add(' ');
  if (token === ' ') {
    out.add('Space');
    out.add('space');
  }
  return [...out];
}

function tokensForEvent(event: KeyboardEventLike): string[] {
  const out = new Set<string>();
  const add = (value: string | undefined): void => {
    if (!value) return;
    for (const token of expandToken(value)) out.add(token);
  };
  add(event.code);
  add(event.key);
  return [...out];
}

function toTarget(value: ActionInputTarget | null | undefined): ActionInputTarget | null {
  if (value !== undefined) return value;
  if (typeof window !== 'undefined') return window as unknown as ActionInputTarget;
  return null;
}

export class ActionInput {
  preventDefault: boolean;

  private target: ActionInputTarget | null = null;
  private readonly actionBindings = new Map<string, Set<string>>();
  private readonly axisBindings = new Map<string, { negative: Set<string>; positive: Set<string> }>();
  private readonly boundTokens = new Set<string>();
  /** Physical key (`code` or `key`) → expanded tokens it contributes. */
  private readonly downKeys = new Map<string, string[]>();
  private readonly tokenCounts = new Map<string, number>();
  private readonly pressedTokens = new Set<string>();
  private readonly releasedTokens = new Set<string>();
  private disposedValue = false;

  constructor(options: ActionInputOptions = {}) {
    this.preventDefault = options.preventDefault ?? true;
    if (options.bindings) {
      for (const [action, codes] of Object.entries(options.bindings)) {
        this.bind(action, ...codes);
      }
    }
    if (options.axes) {
      for (const [axis, binding] of Object.entries(options.axes)) {
        this.bindAxis(axis, binding.negative, binding.positive);
      }
    }
    this.attach(toTarget(options.target));
  }

  get isDisposed(): boolean {
    return this.disposedValue;
  }

  get attached(): boolean {
    return this.target !== null;
  }

  /** Map an action to one or more key codes (or keys). */
  bind(action: string, ...codes: string[]): this {
    if (this.disposedValue || !action) return this;
    let tokens = this.actionBindings.get(action);
    if (!tokens) {
      tokens = new Set();
      this.actionBindings.set(action, tokens);
    }
    for (const code of codes) {
      for (const token of expandToken(code)) {
        tokens.add(token);
        this.boundTokens.add(token);
      }
    }
    return this;
  }

  /** Map an axis to negative/positive key lists (e.g. A/D or ArrowLeft/ArrowRight). */
  bindAxis(axis: string, negative: readonly string[], positive: readonly string[]): this {
    if (this.disposedValue || !axis) return this;
    const binding = { negative: new Set<string>(), positive: new Set<string>() };
    for (const code of negative) {
      for (const token of expandToken(code)) {
        binding.negative.add(token);
        this.boundTokens.add(token);
      }
    }
    for (const code of positive) {
      for (const token of expandToken(code)) {
        binding.positive.add(token);
        this.boundTokens.add(token);
      }
    }
    this.axisBindings.set(axis, binding);
    return this;
  }

  /** Attach listeners to `target` (defaults to the previously supplied target). */
  attach(target?: ActionInputTarget | null): this {
    if (this.disposedValue) return this;
    const next = target === undefined ? this.target : target;
    if (this.target === next) return this;
    this.detach();
    if (!next) return this;
    this.target = next;
    next.addEventListener('keydown', this.onKeyDown);
    next.addEventListener('keyup', this.onKeyUp);
    next.addEventListener('blur', this.onBlur);
    return this;
  }

  detach(): this {
    if (!this.target) return this;
    this.target.removeEventListener('keydown', this.onKeyDown);
    this.target.removeEventListener('keyup', this.onKeyUp);
    this.target.removeEventListener('blur', this.onBlur);
    this.target = null;
    this.clear();
    return this;
  }

  isDown(action: string): boolean {
    return this.matches(this.actionBindings.get(action), this.tokenCounts);
  }

  /** True on the frame a bound key went down (until `endFrame()`). */
  pressed(action: string): boolean {
    return this.matches(this.actionBindings.get(action), this.pressedTokens);
  }

  /** True on the frame a bound key went up (until `endFrame()`). */
  released(action: string): boolean {
    return this.matches(this.actionBindings.get(action), this.releasedTokens);
  }

  /** `-1`, `0` or `+1` for the axis (both directions cancel). */
  axis(axis: string): number {
    const binding = this.axisBindings.get(axis);
    if (!binding) return 0;
    const negative = this.matches(binding.negative, this.tokenCounts) ? 1 : 0;
    const positive = this.matches(binding.positive, this.tokenCounts) ? 1 : 0;
    return positive - negative;
  }

  /** Clear edge sets after a frame has consumed them. */
  endFrame(): void {
    this.pressedTokens.clear();
    this.releasedTokens.clear();
  }

  /** Drop all held keys and edges (keeps bindings and listeners). */
  clear(): void {
    this.downKeys.clear();
    this.tokenCounts.clear();
    this.pressedTokens.clear();
    this.releasedTokens.clear();
  }

  /** Detach listeners, release held state and make later calls no-ops. */
  dispose(): void {
    if (this.disposedValue) return;
    this.detach();
    this.actionBindings.clear();
    this.axisBindings.clear();
    this.boundTokens.clear();
    this.disposedValue = true;
  }

  private matches(set: Set<string> | undefined, source: { has(value: string): boolean; get?(key: string): number | undefined }): boolean {
    if (!set) return false;
    for (const token of set) {
      if (source.has(token)) {
        if (source.get && (source.get(token) ?? 0) <= 0) continue;
        return true;
      }
    }
    return false;
  }

  private isBound(tokens: string[]): boolean {
    for (const token of tokens) if (this.boundTokens.has(token)) return true;
    return false;
  }

  private readonly onKeyDown = (event: KeyboardEventLike): void => {
    if (this.disposedValue) return;
    const tokens = tokensForEvent(event);
    if (tokens.length === 0) return;
    if (this.preventDefault && this.isBound(tokens)) {
      event.preventDefault?.();
    }
    const id = event.code || event.key || '';
    if (!id || event.repeat || this.downKeys.has(id)) return;
    this.downKeys.set(id, tokens);
    for (const token of tokens) {
      const previous = this.tokenCounts.get(token) ?? 0;
      this.tokenCounts.set(token, previous + 1);
      if (previous === 0) this.pressedTokens.add(token);
    }
  };

  private readonly onKeyUp = (event: KeyboardEventLike): void => {
    if (this.disposedValue) return;
    const id = event.code || event.key || '';
    const tokens = this.downKeys.get(id);
    if (!tokens) return;
    this.downKeys.delete(id);
    for (const token of tokens) {
      const previous = this.tokenCounts.get(token) ?? 0;
      if (previous <= 1) {
        this.tokenCounts.delete(token);
        this.releasedTokens.add(token);
      } else {
        this.tokenCounts.set(token, previous - 1);
      }
    }
  };

  private readonly onBlur = (): void => {
    if (this.disposedValue) return;
    for (const token of this.tokenCounts.keys()) this.releasedTokens.add(token);
    this.downKeys.clear();
    this.tokenCounts.clear();
  };
}
