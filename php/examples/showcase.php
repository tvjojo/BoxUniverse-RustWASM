<?php

declare(strict_types=1);

/**
 * Showcase PHP SDK sample: hierarchy, every supported primitive, PBR materials,
 * three lights and a small inline animation script.
 *
 * Regenerates the committed artefacts:
 *
 *   - examples/php/showcase.scene.json
 *   - examples/php/showcase.html
 *
 * Usage:
 *   php php/examples/showcase.php
 */

require_once __DIR__ . '/../autoload.php';

use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

function showcase_demo_builder(): SceneBuilder
{
    return (new SceneBuilder('boxengine-php/1.0'))
        ->background('#0a0f1e')
        // Ground + walkway ---------------------------------------------------
        ->addBox('ground', [24, 0.5, 16], [
            'position' => [0, -0.25, 0],
            'material' => ['kind' => 'standard', 'color' => '#222d42', 'roughness' => 0.88],
        ])
        ->addPlane('walkway', [10, 2.4], [
            'position' => [0, 0.02, 4.6],
            'material' => ['kind' => 'basic', 'color' => '#172033'],
        ])
        // Rotating display group with every primitive ------------------------
        ->addGroup('display', ['position' => [0, 0, 0]])
        ->addBox('hero_box', [1.3, 1.3, 1.3], [
            'position' => [-4.4, 1.15, 0.2],
            'rotation' => [0, 0.5, 0],
            'parent' => 'display',
            'material' => [
                'kind' => 'standard',
                'color' => '#ff8a3d',
                'roughness' => 0.35,
                'metalness' => 0.15,
            ],
            'castShadow' => true,
        ])
        ->addSphere('hero_sphere', 0.85, [
            'position' => [-2.1, 1.35, 0.55],
            'parent' => 'display',
            'material' => [
                'kind' => 'standard',
                'color' => '#3aa0ff',
                'roughness' => 0.2,
                'metalness' => 0.2,
            ],
            'castShadow' => true,
        ])
        ->addCylinder('hero_cylinder', [0.55, 1.8], [
            'position' => [0.2, 1.4, 0.35],
            'parent' => 'display',
            'material' => ['kind' => 'standard', 'color' => '#d2b4ff', 'roughness' => 0.42],
            'castShadow' => true,
        ])
        ->addCone('hero_cone', [0.72, 1.75], [
            'position' => [2.4, 1.375, 0.15],
            'parent' => 'display',
            'material' => [
                'kind' => 'standard',
                'color' => '#ffd166',
                'roughness' => 0.4,
                'metalness' => 0.1,
            ],
            'castShadow' => true,
        ])
        ->addCapsule('hero_capsule', [0.4, 1.8], [
            'position' => [4.5, 1.4, 0.35],
            'parent' => 'display',
            'material' => ['kind' => 'standard', 'color' => '#58d68d', 'roughness' => 0.48],
            'castShadow' => true,
        ])
        // Emissive accent marker ---------------------------------------------
        ->addBox('beacon', [0.55, 0.55, 0.55], [
            'position' => [0, 0.3, 4.6],
            'rotation' => [0, 0.6, 0],
            'material' => [
                'kind' => 'basic',
                'color' => '#9be7ff',
                'emissive' => '#2f8fbf',
            ],
        ])
        // Lights -------------------------------------------------------------
        ->addDirectionalLight('sun', [
            'color' => '#fff4e0',
            'intensity' => 2.5,
            'position' => [6, 10, 7],
            'castShadow' => true,
        ])
        ->addPointLight('rim', [
            'color' => '#7fb7ff',
            'intensity' => 1.5,
            'position' => [-6, 4, -4],
            'range' => 22,
        ])
        ->addSpotLight('spot', [
            'color' => '#ffe0a3',
            'intensity' => 2.0,
            'position' => [2, 6.5, 4],
            'direction' => [-0.3, -1, -0.4],
            'range' => 30,
            'angle' => 35,
        ])
        // Camera -------------------------------------------------------------
        ->setCamera('main', [
            'position' => [10, 7, 14],
            'target' => [0, 1.2, 0],
            'fov' => 46,
            'near' => 0.1,
            'far' => 200,
        ]);
}

function showcase_demo_json(): string
{
    return showcase_demo_builder()->toJson(true);
}

function showcase_demo_script(): string
{
    // Runs inside the generated module script, after the engine boot promise
    // has been created. Rotates the display group so the page is visibly live.
    return <<<'JS'
window.boxengineReady.then((engine) => {
  const started = performance.now();
  window.__showcase = { rotationY: 0, elapsed: 0 };
  function animateShowcase(now) {
    const elapsed = (now - started) / 1000;
    const rotationY = elapsed * 0.35;
    engine.set_rotation('display', 0, rotationY, 0);
    window.__showcase = { rotationY, elapsed };
    requestAnimationFrame(animateShowcase);
  }
  requestAnimationFrame(animateShowcase);
});
JS;
}

function showcase_demo_html(): string
{
    return Engine::page(showcase_demo_builder(), [
        'title' => 'PHP SDK · Showcase scene',
        'canvasId' => 'showcase-stage',
        'wasmPath' => '../../pkg/boxengine_wasm.js',
        'script' => showcase_demo_script(),
    ]);
}

// CLI: regenerate the committed artefacts.
if (PHP_SAPI === 'cli' && isset($argv[0]) && realpath($argv[0]) === __FILE__) {
    $root = dirname(__DIR__, 2);
    $scenePath = $root . '/examples/php/showcase.scene.json';
    $pagePath = $root . '/examples/php/showcase.html';

    $report = showcase_demo_builder()->validate();
    if (!$report['ok']) {
        fwrite(STDERR, "showcase demo scene failed validation:\n");
        foreach ($report['errors'] as $issue) {
            fwrite(STDERR, "  {$issue['path']}: {$issue['message']}\n");
        }
        exit(1);
    }

    file_put_contents($scenePath, showcase_demo_json());
    file_put_contents($pagePath, showcase_demo_html());

    $document = showcase_demo_builder()->build();
    printf(
        "showcase demo: %d nodes, %d lights, %d camera(s), %d warning(s)\n",
        count($document['scene']['nodes']),
        count($document['scene']['lights']),
        count($document['scene']['cameras']),
        count($report['warnings'])
    );
    echo '  examples/php/showcase.scene.json' . "\n";
    echo '  examples/php/showcase.html' . "\n";
}
