<?php

declare(strict_types=1);

/**
 * Basic PHP SDK sample: build a small `.boxscene` scene and render it.
 *
 * Regenerates the committed artefacts:
 *
 *   - examples/php/basic.scene.json
 *   - examples/php/basic.html
 *
 * Usage:
 *   php php/examples/basic.php
 */

require_once __DIR__ . '/../autoload.php';

use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

function basic_demo_builder(): SceneBuilder
{
    return (new SceneBuilder('boxengine-php/1.0'))
        ->background('#101622')
        // Ground -------------------------------------------------------------
        ->addBox('ground', [20, 0.5, 14], [
            'position' => [0, -0.25, 0],
            'material' => ['kind' => 'standard', 'color' => '#263248', 'roughness' => 0.9],
        ])
        // Scene objects ------------------------------------------------------
        ->addBox('pedestal', [2.4, 0.6, 2.4], [
            'position' => [0, 0.3, 0],
            'material' => ['kind' => 'standard', 'color' => '#3c4a63', 'roughness' => 0.65],
        ])
        ->addBox('crate', [1.1, 1.1, 1.1], [
            'position' => [-3.4, 0.8, 0.6],
            'rotation' => [0, 0.55, 0],
            'material' => [
                'kind' => 'standard',
                'color' => '#ff8a3d',
                'roughness' => 0.4,
                'metalness' => 0.1,
            ],
            'castShadow' => true,
        ])
        ->addSphere('ball', 0.8, [
            'position' => [0, 1.7, 0],
            'material' => [
                'kind' => 'standard',
                'color' => '#3aa0ff',
                'roughness' => 0.22,
                'metalness' => 0.15,
            ],
            'castShadow' => true,
        ])
        ->addCylinder('column', [0.45, 1.8], [
            'position' => [3.2, 0.9, -0.4],
            'material' => ['kind' => 'standard', 'color' => '#d2b4ff', 'roughness' => 0.45],
            'castShadow' => true,
        ])
        ->addPlane('carpet', [6, 4], [
            'position' => [0, 0.02, 4.2],
            'material' => ['kind' => 'basic', 'color' => '#1b2433'],
        ])
        // Lights -------------------------------------------------------------
        ->addDirectionalLight('sun', [
            'color' => '#fff4e0',
            'intensity' => 2.4,
            'position' => [5, 9, 6],
            'castShadow' => true,
        ])
        ->addPointLight('fill', [
            'color' => '#7fb7ff',
            'intensity' => 1.2,
            'position' => [-5, 4, -3],
            'range' => 20,
        ])
        // Camera -------------------------------------------------------------
        ->setCamera('main', [
            'position' => [8, 5.5, 12],
            'target' => [0, 1.0, 0],
            'fov' => 48,
            'near' => 0.1,
            'far' => 200,
        ]);
}

function basic_demo_json(): string
{
    return basic_demo_builder()->toJson(true);
}

function basic_demo_html(): string
{
    return Engine::page(basic_demo_builder(), [
        'title' => 'PHP SDK · Basic scene',
        'canvasId' => 'basic-stage',
        'wasmPath' => '../../pkg/boxengine_wasm.js',
    ]);
}

// CLI: regenerate the committed artefacts.
if (PHP_SAPI === 'cli' && isset($argv[0]) && realpath($argv[0]) === __FILE__) {
    $root = dirname(__DIR__, 2);
    $scenePath = $root . '/examples/php/basic.scene.json';
    $pagePath = $root . '/examples/php/basic.html';

    $report = basic_demo_builder()->validate();
    if (!$report['ok']) {
        fwrite(STDERR, "basic demo scene failed validation:\n");
        foreach ($report['errors'] as $issue) {
            fwrite(STDERR, "  {$issue['path']}: {$issue['message']}\n");
        }
        exit(1);
    }

    file_put_contents($scenePath, basic_demo_json());
    file_put_contents($pagePath, basic_demo_html());

    $document = basic_demo_builder()->build();
    printf(
        "basic demo: %d nodes, %d lights, %d camera(s), %d warning(s)\n",
        count($document['scene']['nodes']),
        count($document['scene']['lights']),
        count($document['scene']['cameras']),
        count($report['warnings'])
    );
    echo '  examples/php/basic.scene.json' . "\n";
    echo '  examples/php/basic.html' . "\n";
}
