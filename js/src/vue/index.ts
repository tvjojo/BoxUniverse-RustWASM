/**
 * Vue 3 adapter for BoxEngine (`@boxuniverse/boxengine/vue`).
 *
 * ```vue
 * <BoxEngineCanvas
 *   style="width: 100%; height: 100%"
 *   :setup="(engine) => { engine.create_mesh('cube', 'box'); }"
 * />
 * ```
 *
 * The canvas/engine lifecycle is shared with the React adapter through
 * `EngineHost`; this module only wires Vue lifecycle hooks and props.
 */

import {
  defineComponent,
  h,
  onBeforeUnmount,
  onMounted,
  ref,
  useId,
  watch,
} from 'vue';
import type { PropType } from 'vue';
import { EngineHost, defaultEngineFactory } from '../host/engineHost.js';
import type { BoxEngineFactory, BoxEngineLike } from '../host/engineHost.js';

export { canvasSize, defaultEngineFactory, resolvePixelRatio } from '../host/engineHost.js';
export type {
  BoxEngineFactory,
  BoxEngineLike,
  EngineHostOptions,
} from '../host/engineHost.js';

/**
 * Canvas + BoxEngine lifecycle component.
 *
 * `expose()` publishes `{ engine, canvas }` for template refs. In SSR the
 * canvas renders normally and the engine is never imported.
 */
export const BoxEngineCanvas = defineComponent({
  name: 'BoxEngineCanvas',
  props: {
    /** Called once after `initialize()` (add meshes/lights/camera here). */
    setup: {
      type: Function as PropType<(engine: BoxEngineLike) => void>,
      default: undefined,
    },
    /** Called once the engine is initialized (after `setup`). */
    onReady: {
      type: Function as PropType<(engine: BoxEngineLike) => void>,
      default: undefined,
    },
    /** Called after every rendered frame. */
    onFrame: {
      type: Function as PropType<(engine: BoxEngineLike, now: number) => void>,
      default: undefined,
    },
    /** Engine/factory and render-loop failures. */
    onError: {
      type: Function as PropType<(error: Error) => void>,
      default: undefined,
    },
    /** Follow the canvas CSS size via `ResizeObserver` (default `true`). */
    autoResize: { type: Boolean, default: true },
    /** Device-pixel multiplier; clamped to 0.5..3. */
    pixelRatio: { type: Number, default: undefined },
    /** Drive `engine.render(now)` with requestAnimationFrame (default `true`). */
    renderLoop: { type: Boolean, default: true },
    /** Override engine creation (tests, pre-booted engines). */
    createEngine: {
      type: Function as PropType<BoxEngineFactory>,
      default: undefined,
    },
  },
  setup(props, { attrs, expose }) {
    const canvasRef = ref<HTMLCanvasElement | null>(null);
    const hostRef = ref<EngineHost | null>(null);
    const generated = useId();
    const canvasId = (attrs.id as string | undefined) ?? `boxengine-${generated.replace(/[^A-Za-z0-9_-]/g, '')}`;

    onMounted(() => {
      const host = new EngineHost({
        canvasId,
        getCanvas: () => canvasRef.value,
        createEngine: (id) => {
          const factory = props.createEngine;
          return factory ? factory(id) : defaultEngineFactory(id);
        },
        setup: (engine) => props.setup?.(engine),
        onReady: (engine) => props.onReady?.(engine),
        onFrame: (engine, now) => props.onFrame?.(engine, now),
        onError: (error) => props.onError?.(error),
        autoResize: props.autoResize,
        pixelRatio: props.pixelRatio,
        renderLoop: props.renderLoop,
      });
      hostRef.value = host;
      void host.start();
    });

    onBeforeUnmount(() => {
      hostRef.value?.dispose();
      hostRef.value = null;
    });

    watch(
      () => [props.autoResize, props.pixelRatio, props.renderLoop] as const,
      () => {
        hostRef.value?.configure({
          autoResize: props.autoResize,
          pixelRatio: props.pixelRatio,
          renderLoop: props.renderLoop,
        });
      },
      { flush: 'post' },
    );

    expose({
      get engine() {
        return hostRef.value?.engine ?? null;
      },
      get canvas() {
        return canvasRef.value;
      },
    });

    return () =>
      h('canvas', {
        ...attrs,
        id: canvasId,
        ref: canvasRef,
        'data-boxengine-vue': '',
        style: attrs.style ?? { display: 'block' },
      });
  },
});
