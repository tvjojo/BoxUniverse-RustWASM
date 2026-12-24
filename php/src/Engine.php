<?php

declare(strict_types=1);

namespace BoxEngine;

/**
 * BoxEngine PHP SDK — server-side page generation (P2-D2).
 *
 * A PHP request builds a `.boxscene` document with {@see SceneBuilder} and
 * renders a self-contained HTML page that boots the WASM engine and loads the
 * document through `engine.boxscene_load(...)`.
 *
 * ```php
 * echo Engine::page((new SceneBuilder())->addBox('cube', [1, 1, 1]));
 * ```
 */
class Engine
{
    private string $canvasId;
    private array $options;

    /**
     * @param string $canvasId DOM id of the canvas element
     * @param array $options Engine options echoed into the page bootstrap
     */
    public function __construct(string $canvasId = 'boxscene-stage', array $options = [])
    {
        $this->canvasId = $canvasId;
        $this->options = array_merge([
            'backend' => 'auto',
            'antialias' => true,
            'alpha' => false,
            'pixel_ratio' => 1.0,
            'debug' => false,
            'max_fps' => 60,
        ], $options);
    }

    public function getCanvasId(): string
    {
        return $this->canvasId;
    }

    /** @return array<string, mixed> */
    public function getOptions(): array
    {
        return $this->options;
    }

    /**
     * One-liner: build a complete interactive page from a scene.
     *
     * ```php
     * echo Engine::page($scene, ['title' => 'My scene']);
     * ```
     *
     * @param array<string, mixed> $options title / canvasId / wasmPath / hud
     */
    public static function page(SceneBuilder $scene, array $options = []): string
    {
        $canvasId = (string) ($options['canvasId'] ?? 'boxscene-stage');
        return (new self($canvasId))->renderPage($scene, $options);
    }

    /**
     * Render the canvas element.
     *
     * @param array<string, mixed> $attributes Additional HTML attributes
     */
    public function renderCanvas(array $attributes = []): string
    {
        $defaultAttributes = [
            'id' => $this->canvasId,
            'width' => 800,
            'height' => 600,
            'style' => 'width: 100%; height: 100%; display: block;',
        ];

        $attrs = array_merge($defaultAttributes, $attributes);
        $attrString = '';
        foreach ($attrs as $key => $value) {
            $attrString .= sprintf(' %s="%s"', htmlspecialchars((string) $key), htmlspecialchars((string) $value));
        }

        return "<canvas{$attrString}></canvas>";
    }

    /**
     * Render the complete HTML page for a scene.
     *
     * The page is self-contained: the `.boxscene` document is inlined with
     * JSON-safe escaping, and the only external dependency is the WASM module.
     *
     * @param array<string, mixed> $options title / canvasId / wasmPath / hud / script
     */
    public function renderPage(?SceneBuilder $scene = null, array $options = []): string
    {
        $canvasId = (string) ($options['canvasId'] ?? $this->canvasId);
        if (!preg_match('/^[A-Za-z0-9_-]+$/', $canvasId)) {
            throw new BoxSceneException(
                'canvasId "' . $canvasId . '" must match [A-Za-z0-9_-]+ (it is interpolated into HTML)',
                [['code' => 'invalid_field_type', 'path' => '$/options/canvasId', 'message' => 'unsafe canvas id']]
            );
        }

        $title = htmlspecialchars((string) ($options['title'] ?? 'BoxEngine scene'), ENT_QUOTES);
        $wasmPath = (string) ($options['wasmPath'] ?? './boxengine_wasm.js');
        $hud = ($options['hud'] ?? true) !== false;
        $extraScript = isset($options['script']) ? "\n" . (string) $options['script'] . "\n" : '';

        $document = $scene?->buildValidated() ?? [
            'version' => SceneBuilder::VERSION,
            'scene' => ['nodes' => [], 'lights' => [], 'cameras' => []],
        ];
        $json = json_encode($document, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        if ($json === false) {
            throw new BoxSceneException('failed to encode .boxscene: ' . json_last_error_msg());
        }

        $canvasIdJson = json_encode($canvasId, JSON_UNESCAPED_SLASHES | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        $wasmPathJson = json_encode($wasmPath, JSON_UNESCAPED_SLASHES | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        $optionsJson = json_encode($this->options, JSON_UNESCAPED_SLASHES | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        $hudStyle = $hud ? '' : 'display: none;';

        return <<<HTML
<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<meta name="generator" content="boxengine-php/1.0" />
<title>{$title}</title>
<link rel="icon" href="data:," />
<style>
  html, body { margin: 0; height: 100%; background: #05060a; overflow: hidden;
    font-family: system-ui, -apple-system, sans-serif; }
  #{$canvasId} { display: block; width: 100vw; height: 100vh; }
  #hud { position: fixed; left: 12px; top: 12px; padding: 8px 10px; border-radius: 6px;
    background: rgba(0,0,0,.62); color: #9fb4d8; font: 12px/1.5 ui-monospace, monospace;
    white-space: pre; pointer-events: none; {$hudStyle}}
  #error { position: fixed; inset: 0; display: none; place-items: center; text-align: center;
    background: rgba(5,6,10,.92); color: #ff8f8f; font: 14px/1.7 ui-monospace, monospace;
    padding: 24px; white-space: pre-wrap; }
</style>
</head>
<body>
{$this->renderCanvas()}

<div id="hud">initialising…</div>
<div id="error"></div>

<script type="module">
import init, { BoxEngineWasm } from {$wasmPathJson};

const sceneData = {$json};
const canvasId = {$canvasIdJson};
const engineOptions = {$optionsJson};

function fail(message) {
  const overlay = document.getElementById('error');
  overlay.style.display = 'grid';
  overlay.textContent = message;
  document.getElementById('hud').textContent = 'error';
  console.error('[boxscene]', message);
  window.__boxscene = { ok: false, errors: [{ code: 'bootstrap', path: '\$', message }] };
}

window.boxengineReady = (async () => {
  await init();
  const engine = new BoxEngineWasm(canvasId);
  engine.initialize();
  engine.set_demo('scene');

  const report = JSON.parse(engine.boxscene_validate(JSON.stringify(sceneData)));
  if (!report.ok) {
    const summary = report.errors.map((e) => e.path + ': ' + e.message).join('\\n');
    fail('.boxscene failed validation:\\n' + summary);
    throw new Error('invalid .boxscene');
  }
  engine.boxscene_load(JSON.stringify(sceneData));

  window.__boxengine = engine;
  window.__boxscene = {
    ok: true,
    source: 'php',
    errors: report.errors,
    warnings: report.warnings,
    loadedWarnings: engine.boxscene_warnings(),
    objectCount: engine.object_count(),
    lightCount: sceneData.scene && sceneData.scene.lights ? sceneData.scene.lights.length : 0,
    cameraPosition: Array.from(engine.camera_position()),
    shadows: engine.shadows_enabled(),
  };

  const resize = () => {
    const canvas = document.getElementById(canvasId);
    if (canvas) engine.resize(canvas.clientWidth, canvas.clientHeight);
  };
  window.addEventListener('resize', resize);
  resize();
  return engine;
})();

let last = performance.now();
function frame(now) {
  const engine = window.__boxengine;
  if (engine) {
    last = now;
    engine.render(now);
    const hud = document.getElementById('hud');
    if (hud) {
      const scene = engine.scene_stats();
      const box = window.__boxscene;
      hud.textContent =
        'source      .boxscene v1 (boxengine-php)\\n' +
        'objects     ' + box.objectCount + '  lights ' + engine.light_count() + '\\n' +
        'warnings    ' + (box.warnings.length + box.loadedWarnings.length) + '\\n' +
        'draw calls  ' + scene[0] + '   culled ' + scene[1] + '\\n' +
        'fps         ' + engine.fps().toFixed(1);
    }
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);{$extraScript}
</script>
</body>
</html>
HTML;
    }

    /**
     * Module script for embedding into an existing page: initialises the
     * engine and exposes `window.boxengineReady` / `window.boxengine`.
     *
     * @param array<string, mixed> $options wasmPath
     */
    public function renderInitScript(array $options = []): string
    {
        $wasmPath = (string) ($options['wasmPath'] ?? './boxengine_wasm.js');
        $optionsJson = json_encode($this->options, JSON_UNESCAPED_SLASHES | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        $canvasIdJson = json_encode($this->canvasId, JSON_UNESCAPED_SLASHES | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        $wasmPathJson = json_encode($wasmPath, JSON_UNESCAPED_SLASHES | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);

        return <<<HTML
<script type="module">
    import init, { BoxEngineWasm } from {$wasmPathJson};

    const engineOptions = {$optionsJson};

    window.boxengineReady = (async () => {
        await init();
        const engine = new BoxEngineWasm({$canvasIdJson});
        engine.initialize();
        engine.set_demo('scene');
        window.boxengine = engine;

        window.addEventListener('resize', () => {
            const canvas = document.getElementById({$canvasIdJson});
            if (canvas && window.boxengine) {
                window.boxengine.resize(canvas.clientWidth, canvas.clientHeight);
            }
        });

        return engine;
    })();
</script>
HTML;
    }

    /**
     * Script snippet that loads a scene document into an already-booted engine.
     */
    public function generateSceneScript(SceneBuilder $scene): string
    {
        $document = $scene->buildValidated();
        $json = json_encode($document, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT);
        if ($json === false) {
            throw new BoxSceneException('failed to encode .boxscene: ' . json_last_error_msg());
        }

        return <<<JS
// BoxEngine .boxscene loader
const sceneData = {$json};
await window.boxengineReady;
const report = JSON.parse(window.boxengine.boxscene_validate(JSON.stringify(sceneData)));
if (!report.ok) {
    throw new Error('invalid .boxscene: ' + report.errors.map((e) => e.path + ': ' + e.message).join('; '));
}
window.boxengine.boxscene_load(JSON.stringify(sceneData));
JS;
    }
}