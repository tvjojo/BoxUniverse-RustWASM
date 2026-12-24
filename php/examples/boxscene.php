<?php

declare(strict_types=1);

/**
 * P2-D2 demo: build the canonical `.boxscene` sample in PHP and render it.
 *
 * Regenerates the committed artefacts:
 *
 *   - examples/php/boxscene.scene.json
 *   - examples/php/boxscene.html
 *
 * The scene mirrors `js/src/sdk/demo-scene.ts` exactly, so
 * `js/tests/node-sdk.test.ts` can assert PHP and TypeScript produce the same
 * document (cross-language parity), and `php/tests/run.php` asserts the
 * committed files match this generator (drift guard).
 *
 * Usage:
 *   php php/examples/boxscene.php
 */

require_once __DIR__ . '/../autoload.php';

use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

function boxscene_demo_builder(): SceneBuilder
{
    return (new SceneBuilder('boxengine-php/1.0'))
        ->background('#0b1020')
        ->baseUrl('assets/')
        ->asset('env/studio.hdr', 'hdr', [
            'id' => 'env',
            'bytes' => 1048576,
            'sha256' => 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
        ])
        // Ground + plinth ----------------------------------------------------
        ->addBox('ground', [24, 0.5, 16], [
            'position' => [0, -0.25, 0],
            'material' => ['kind' => 'standard', 'color' => '#2a3446', 'roughness' => 0.9],
        ])
        ->addBox('plinth', [6, 1, 4], [
            'position' => [-2, 0.5, 0],
            'material' => ['kind' => 'standard', 'color' => '#3c4a63', 'roughness' => 0.7],
        ])
        // A Group node carries the little props (hierarchy proof) -------------
        ->addGroup('props', ['position' => [0, 0, 0]])
        ->addBox('cube', [1.2, 1.2, 1.2], [
            'position' => [-3.5, 1.6, 0],
            'rotation' => [0, 0.5, 0],
            'parent' => 'props',
            'material' => ['kind' => 'standard', 'color' => '#ff8a3d', 'roughness' => 0.35, 'metalness' => 0.1],
        ])
        ->addSphere('sphere', 0.8, [
            'position' => [-1.2, 1.8, 0.2],
            'parent' => 'props',
            'material' => ['kind' => 'standard', 'color' => '#3aa0ff', 'roughness' => 0.2],
        ])
        ->addCapsule('capsule', [0.35, 1.6], [
            'position' => [1.2, 1.8, -0.3],
            'parent' => 'props',
            'material' => ['kind' => 'standard', 'color' => '#58d68d', 'roughness' => 0.5],
        ])
        ->addCylinder('cylinder', [0.45, 1.4], [
            'position' => [3.2, 1.7, 0],
            'parent' => 'props',
            'material' => ['kind' => 'standard', 'color' => '#d2b4ff', 'roughness' => 0.45],
        ])
        ->addCone('cone', [0.6, 1.5], [
            'position' => [4.8, 1.75, -1.6],
            'parent' => 'props',
            'material' => ['kind' => 'standard', 'color' => '#ffd166', 'roughness' => 0.4],
        ])
        ->addPlane('carpet', [8, 6], [
            'position' => [0, 0.02, 5],
            'material' => ['kind' => 'basic', 'color' => '#1b2433'],
        ])
        // Lights -------------------------------------------------------------
        ->addDirectionalLight('sun', [
            'color' => '#fff4e0',
            'intensity' => 2.6,
            'position' => [5, 10, 6],
            'castShadow' => true,
        ])
        ->addPointLight('rim', [
            'color' => '#7fb7ff',
            'intensity' => 1.4,
            'position' => [-5, 4, -4],
            'range' => 20,
        ])
        ->addSpotLight('spot', [
            'color' => '#ffe0a3',
            'intensity' => 2.0,
            'position' => [2, 6, 4],
            'direction' => [-0.3, -1, -0.4],
            'range' => 30,
            'angle' => 35,
        ])
        // Camera -------------------------------------------------------------
        ->setCamera('main', [
            'position' => [9, 6, 13],
            'target' => [0, 1, 0],
            'fov' => 48,
            'near' => 0.1,
            'far' => 200,
        ]);
}

function boxscene_demo_json(): string
{
    return boxscene_demo_builder()->toJson(true);
}

function boxscene_demo_html(): string
{
    return Engine::page(boxscene_demo_builder(), [
        'title' => 'P2-D · .boxscene v1 · PHP SDK',
        'canvasId' => 'boxscene-stage',
        'wasmPath' => '../../pkg/boxengine_wasm.js',
    ]);
}

// CLI: regenerate the committed artefacts.
if (PHP_SAPI === 'cli' && isset($argv[0]) && realpath($argv[0]) === __FILE__) {
    $root = dirname(__DIR__, 2);
    $scenePath = $root . '/examples/php/boxscene.scene.json';
    $pagePath = $root . '/examples/php/boxscene.html';

    $report = boxscene_demo_builder()->validate();
    if (!$report['ok']) {
        fwrite(STDERR, "demo scene failed validation:\n");
        foreach ($report['errors'] as $issue) {
            fwrite(STDERR, "  {$issue['path']}: {$issue['message']}\n");
        }
        exit(1);
    }

    file_put_contents($scenePath, boxscene_demo_json());
    file_put_contents($pagePath, boxscene_demo_html());

    $document = boxscene_demo_builder()->build();
    printf(
        "boxscene demos: %d nodes, %d lights, %d camera(s), %d warning(s)\n",
        count($document['scene']['nodes']),
        count($document['scene']['lights']),
        count($document['scene']['cameras']),
        count($report['warnings'])
    );
    echo '  examples/php/boxscene.scene.json' . "\n";
    echo '  examples/php/boxscene.html' . "\n";
}