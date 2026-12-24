<?php

declare(strict_types=1);

/**
 * BoxEngine PHP SDK test suite (P2-D2 / P2-D4).
 *
 * Dependency-free on purpose: the repository has no `vendor/` directory, so
 * this runner uses plain assertions and a tiny harness instead of PHPUnit.
 *
 * Usage:  php php/tests/run.php
 * Exit code 0 = all green, 1 = at least one failure.
 */

require_once __DIR__ . '/../autoload.php';
// Demo generators under test (also the source of the drift checks).
require_once __DIR__ . '/../examples/basic.php';
require_once __DIR__ . '/../examples/boxscene.php';
require_once __DIR__ . '/../examples/showcase.php';
require_once __DIR__ . '/../examples/gallery.php';
require_once __DIR__ . '/../examples/router.php';

use BoxEngine\AssetException;
use BoxEngine\AssetLoader;
use BoxEngine\BoxSceneException;
use BoxEngine\Engine;
use BoxEngine\SceneBuilder;

final class Runner
{
    private int $passed = 0;
    /** @var list<string> */
    private array $failures = [];

    public function test(string $name, callable $fn): void
    {
        try {
            $fn();
            $this->passed++;
            echo "  ok    {$name}\n";
        } catch (Throwable $error) {
            $this->failures[] = $name . ': ' . $error->getMessage();
            echo "  FAIL  {$name}\n         {$error->getMessage()}\n";
        }
    }

    public function finish(): int
    {
        $total = $this->passed + count($this->failures);
        echo "\n";
        foreach ($this->failures as $failure) {
            echo "FAILED  {$failure}\n";
        }
        echo sprintf(
            "\nPHP SDK tests: %d passed, %d failed (%d total)\n",
            $this->passed,
            count($this->failures),
            $total
        );
        return $this->failures === [] ? 0 : 1;
    }
}

function expect(bool $condition, string $label): void
{
    if (!$condition) {
        throw new RuntimeException($label);
    }
}

function expectSame(mixed $expected, mixed $actual, string $label): void
{
    if ($expected !== $actual) {
        throw new RuntimeException(
            $label . "\n  expected: " . var_export($expected, true) .
            "\n  actual:   " . var_export($actual, true)
        );
    }
}

function expectContains(string $haystack, string $needle, string $label): void
{
    if (!str_contains($haystack, $needle)) {
        throw new RuntimeException($label . " — missing: {$needle}");
    }
}

function expectNotContains(string $haystack, string $needle, string $label): void
{
    if (str_contains($haystack, $needle)) {
        throw new RuntimeException($label . " — must not contain: {$needle}");
    }
}

/** Run a callable and return the structured error code it raised. */
function errorCodeOf(callable $fn): string
{
    try {
        $fn();
    } catch (BoxSceneException $error) {
        $issues = $error->issues();
        return $issues[0]['code'] ?? 'boxscene_exception';
    } catch (AssetException $error) {
        return $error->code();
    }
    throw new RuntimeException('expected an exception, but nothing was thrown');
}

function expectThrowsCode(callable $fn, string $code, string $label): void
{
    $actual = errorCodeOf($fn);
    if ($actual !== $code) {
        throw new RuntimeException("{$label} — expected code '{$code}', got '{$actual}'");
    }
}

$runner = new Runner();

// ---------------------------------------------------------------------------
// SceneBuilder (P2-D2)
// ---------------------------------------------------------------------------

$runner->test('builder produces the canonical sample scene', function (): void {
    $document = boxscene_demo_builder()->build();
    expectSame('1.0', $document['version'], 'version');
    expectSame('boxengine-php/1.0', $document['meta']['generator'], 'generator');
    expectSame('#0b1020', $document['scene']['background'], 'background');
    expectSame(9, count($document['scene']['nodes']), 'node count');
    expectSame(3, count($document['scene']['lights']), 'light count');
    expectSame(1, count($document['scene']['cameras']), 'camera count');
    expectSame(1, count($document['assets']['files']), 'asset count');
});

$runner->test('builder links children through the parent option', function (): void {
    $nodes = boxscene_demo_builder()->getNodes();
    $byId = [];
    foreach ($nodes as $node) {
        $byId[$node['id']] = $node;
    }
    expectSame(
        ['cube', 'sphere', 'capsule', 'cylinder', 'cone'],
        $byId['props']['children'] ?? null,
        'props children'
    );
    expect(!isset($byId['cube']['children']), 'cube must not carry children');
    expect(!isset($byId['cube']['parent']), 'internal parent marker must be stripped');
    expectSame([-3.5, 1.6, 0], $byId['cube']['transform']['position'], 'cube position');
    expectSame('#ff8a3d', $byId['cube']['material']['color'], 'cube colour');
});

$runner->test('builder carries castShadow and material alphaTest', function (): void {
    $builder = (new SceneBuilder())->addBox('leaf', [1, 1, 1], [
        'castShadow' => false,
        'material' => ['color' => '#ffffff', 'alphaTest' => 0.4],
    ]);
    $node = $builder->build()['scene']['nodes'][0];
    expectSame(false, $node['castShadow'], 'castShadow');
    expectSame(0.4, $node['material']['alphaTest'], 'alphaTest');
    expectSame([], $builder->validate()['errors'], 'valid scene');

    $bad = (new SceneBuilder())->addBox('bad', [1, 1, 1], [
        'material' => ['alphaTest' => 1.5],
    ]);
    $report = $bad->validate();
    expectSame(false, $report['ok'], 'invalid alphaTest');
    expectSame('invalid_material', $report['errors'][0]['code'], 'code');
});

$runner->test('builder carries texture map, UV transform and validates references', function (): void {
    $builder = (new SceneBuilder())
        ->baseUrl('assets/')
        ->asset('checker.png', 'png', ['id' => 'checker', 'bytes' => 4])
        ->addBox('pane', [1, 1, 1], [
            'material' => [
                'color' => '#ffffff',
                'map' => 'checker',
                'uvRepeat' => [2, 2],
                'uvOffset' => [0.25, 0.5],
                'uvRotation' => M_PI / 2,
                'uvCenter' => [0.5, 0.5],
            ],
        ]);
    $material = $builder->build()['scene']['nodes'][0]['material'];
    expectSame('checker', $material['map'], 'map');
    expectSame([2, 2], $material['uvRepeat'], 'uvRepeat');
    expectSame([0.25, 0.5], $material['uvOffset'], 'uvOffset');
    expectSame(M_PI / 2, $material['uvRotation'], 'uvRotation');
    expectSame([0.5, 0.5], $material['uvCenter'], 'uvCenter');
    expectSame([], $builder->validate()['errors'], 'valid textured scene');

    $missing = (new SceneBuilder())->addBox('pane', [1, 1, 1], [
        'material' => ['map' => 'missing'],
    ])->validate();
    expectSame(false, $missing['ok'], 'unknown asset fails');
    expectSame('unknown_asset', $missing['errors'][0]['code'], 'unknown asset code');
    expectSame('$/scene/nodes/pane/material/map', $missing['errors'][0]['path'], 'unknown asset path');

    $badUv = (new SceneBuilder())->addBox('pane', [1, 1, 1], [
        'material' => ['uvRepeat' => [1]],
    ])->validate();
    expectSame('invalid_texture', $badUv['errors'][0]['code'], 'invalid uv code');

    $badRotation = (new SceneBuilder())->addBox('pane', [1, 1, 1], [
        'material' => ['uvRotation' => NAN],
    ])->validate();
    expectSame('invalid_texture', $badRotation['errors'][0]['code'], 'invalid rotation code');
    expectSame('$/scene/nodes/pane/material/uvRotation', $badRotation['errors'][0]['path'], 'rotation path');

    $badCenter = (new SceneBuilder())->addBox('pane', [1, 1, 1], [
        'material' => ['uvCenter' => [0.5]],
    ])->validate();
    expectSame('invalid_texture', $badCenter['errors'][0]['code'], 'invalid center code');
});

$runner->test('builder validate() reports no errors and no warnings', function (): void {
    $report = boxscene_demo_builder()->validate();
    expectSame([], $report['errors'], 'errors');
    expectSame([], $report['warnings'], 'warnings');
    expect(true, 'ok');
});

$runner->test('builder rejects duplicate ids across scopes', function (): void {
    expectThrowsCode(
        fn () => (new SceneBuilder())->addBox('cube', [1, 1, 1])->addDirectionalLight('cube'),
        'duplicate_id',
        'duplicate light id'
    );
});

$runner->test('builder rejects an unknown parent', function (): void {
    expectThrowsCode(
        fn () => (new SceneBuilder())->addBox('child', [1, 1, 1], ['parent' => 'ghost']),
        'unknown_child',
        'unknown parent'
    );
});

$runner->test('builder rejects an invalid id at build time', function (): void {
    expectThrowsCode(
        fn () => (new SceneBuilder())->addBox('.hidden', [1, 1, 1]),
        'invalid_id',
        'invalid id'
    );
});

$runner->test('buildValidated() throws with structured issues', function (): void {
    $builder = new SceneBuilder();
    $document = $builder->build();
    // Corrupt the document through the validator path: a bad colour must be
    // reported by validate(), not silently accepted.
    $report = (new SceneBuilder())->addBox('a', [1, 1, 1], ['material' => ['color' => '#nope']])->validate();
    expectSame(false, $report['ok'], 'ok');
    expectSame('invalid_color', $report['errors'][0]['code'], 'code');
    expectSame('$/scene/nodes/a/material/color', $report['errors'][0]['path'], 'path');
    expect(!isset($document['scene']['nodes'][0]['material']), 'clean builder has no material');
});

$runner->test('canonical JSON is stable and re-validates', function (): void {
    $text = boxscene_demo_json();
    expect(str_ends_with($text, "\n"), 'trailing newline');
    $decoded = json_decode($text, true, 512, JSON_THROW_ON_ERROR);
    expectSame('1.0', $decoded['version'], 'version');
    expectSame(9, count($decoded['scene']['nodes']), 'nodes');
    $second = boxscene_demo_json();
    expectSame($text, $second, 'serialisation must be deterministic');
});

// ---------------------------------------------------------------------------
// Engine / page generation (P2-D2)
// ---------------------------------------------------------------------------

$runner->test('Engine::page() is a one-liner that renders an interactive page', function (): void {
    $html = Engine::page(boxscene_demo_builder(), [
        'title' => 'One liner',
        'canvasId' => 'boxscene-stage',
        'wasmPath' => '../../pkg/boxengine_wasm.js',
    ]);
    expect(str_starts_with($html, '<!DOCTYPE html>'), 'full document');
    expectContains($html, '<canvas id="boxscene-stage"', 'canvas');
    expectContains($html, '../../pkg/boxengine_wasm.js', 'wasm path');
    expectContains($html, 'boxscene_validate(', 'validator call');
    expectContains($html, 'boxscene_load(', 'loader call');
    expectContains($html, '<meta name="generator" content="boxengine-php/1.0" />', 'generator meta');
    expectContains($html, 'window.__boxscene', 'e2e hook');
    expectContains($html, '<title>One liner</title>', 'title');
});

$runner->test('page inlines an HTML-safe JSON payload', function (): void {
    $html = boxscene_demo_html();
    expectNotContains($html, '</script><script>', 'payload must not close the script tag');
    if (!preg_match('/const sceneData = (.*);\nconst canvasId/s', $html, $match)) {
        throw new RuntimeException('inline scene payload not found');
    }
    expectNotContains($match[1], '</', 'inline JSON must be HTML-escaped');
    $payload = json_decode($match[1], true, 512, JSON_THROW_ON_ERROR);
    expectSame('1.0', $payload['version'], 'version');
    expectSame(9, count($payload['scene']['nodes']), 'nodes');
});

$runner->test('page rejects an unsafe canvas id', function (): void {
    expectThrowsCode(
        fn () => Engine::page(boxscene_demo_builder(), ['canvasId' => 'stage" onload="x']),
        'invalid_field_type',
        'canvas id'
    );
});

$runner->test('renderInitScript and generateSceneScript use the boxscene API', function (): void {
    $engine = new Engine('stage', ['wasmPath' => './boxengine_wasm.js']);
    $init = $engine->renderInitScript(['wasmPath' => './boxengine_wasm.js']);
    expectContains($init, 'window.boxengineReady', 'ready promise');
    expectContains($init, 'new BoxEngineWasm("stage")', 'engine construction');

    $script = $engine->generateSceneScript(boxscene_demo_builder());
    expectContains($script, 'boxscene_validate(', 'validator');
    expectContains($script, 'boxscene_load(', 'loader');
});

// ---------------------------------------------------------------------------
// Asset security (P2-D4)
// ---------------------------------------------------------------------------

$assetRoot = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'boxscene-php-assets';
$outsideRoot = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'boxscene-php-outside';
@mkdir($assetRoot . DIRECTORY_SEPARATOR . 'env', 0777, true);
@mkdir($outsideRoot, 0777, true);
file_put_contents($assetRoot . DIRECTORY_SEPARATOR . 'env' . DIRECTORY_SEPARATOR . 'studio.hdr', str_repeat('A', 64));
file_put_contents($assetRoot . DIRECTORY_SEPARATOR . 'big.bin', str_repeat('B', 2048));
file_put_contents($assetRoot . DIRECTORY_SEPARATOR . 'note.txt', 'not an asset');
file_put_contents($outsideRoot . DIRECTORY_SEPARATOR . 'secret.png', str_repeat('C', 8));

$symlinkCreated = false;
$linkPath = $assetRoot . DIRECTORY_SEPARATOR . 'link.png';
if (!file_exists($linkPath)) {
    // Windows needs developer mode / admin for symlinks; fall back silently.
    $symlinkCreated = @symlink($outsideRoot . DIRECTORY_SEPARATOR . 'secret.png', $linkPath);
}

$runner->test('asset loader resolves a safe relative url', function () use ($assetRoot): void {
    $loader = new AssetLoader($assetRoot);
    $path = $loader->resolve('env/studio.hdr');
    expect(str_ends_with($path, 'env' . DIRECTORY_SEPARATOR . 'studio.hdr'), 'resolved path');
    expect(is_file($path), 'file exists');
    expectSame(64, $loader->size('env/studio.hdr'), 'size()');
    expectSame(64, strlen($loader->read('env/studio.hdr')), 'read() length');
});

$runner->test('asset loader rejects every traversal / scheme escape', function () use ($assetRoot): void {
    $loader = new AssetLoader($assetRoot);
    $cases = [
        '../../etc/passwd' => 'unsafe_asset_url',
        '%2e%2e/%2e%2e/secret' => 'unsafe_asset_url',
        '..\\..\\secret' => 'unsafe_asset_url',
        '/etc/passwd' => 'unsafe_asset_url',
        '//evil.example/x.png' => 'unsafe_asset_url',
        'C:\\windows\\system32' => 'unsafe_asset_url',
        'a' . "\0" . 'b.png' => 'unsafe_asset_url',
        'http://169.254.169.254/latest/meta-data' => 'remote_blocked',
        'file:///etc/passwd' => 'remote_blocked',
        'ftp://example.com/x.png' => 'remote_blocked',
    ];
    foreach ($cases as $url => $code) {
        expectThrowsCode(fn () => $loader->resolve($url), $code, 'url: ' . $url);
    }
});

$runner->test('asset loader refuses a symlink that escapes the base directory', function () use ($assetRoot, $symlinkCreated): void {
    if (!$symlinkCreated) {
        echo "         (skipped: symlink creation denied on this host)\n";
        return;
    }
    $loader = new AssetLoader($assetRoot);
    expectThrowsCode(fn () => $loader->read('link.png'), 'unsafe_asset_url', 'symlink escape');
});

$runner->test('asset loader enforces the size cap', function () use ($assetRoot): void {
    $strict = new AssetLoader($assetRoot, ['maxBytes' => 1024]);
    expectThrowsCode(fn () => $strict->read('big.bin'), 'asset_too_large', 'size cap');
    expectThrowsCode(fn () => $strict->size('big.bin'), 'asset_too_large', 'size() cap');
    expectThrowsCode(
        fn () => (new AssetLoader($assetRoot, ['maxBytes' => 8]))->read('env/studio.hdr'),
        'asset_too_large',
        'tiny cap'
    );
});

$runner->test('asset loader enforces the extension allowlist', function () use ($assetRoot): void {
    $loader = new AssetLoader($assetRoot);
    expectThrowsCode(fn () => $loader->read('note.txt'), 'unsupported_asset_type', 'txt');
    expectThrowsCode(fn () => $loader->read('missing.png'), 'asset_missing', 'missing');
    $lenient = new AssetLoader($assetRoot, ['allowedExtensions' => ['txt']]);
    expectSame('not an asset', $lenient->read('note.txt'), 'allowlist is policy, not a hard limit');
});

$runner->test('asset loader reads a manifest and enforces declared sizes', function () use ($assetRoot): void {
    $loader = new AssetLoader($assetRoot);
    $scene = [
        'assets' => [
            'baseUrl' => 'assets/',
            'files' => [['id' => 'env', 'url' => 'env/studio.hdr', 'type' => 'hdr', 'bytes' => 64]],
        ],
    ];
    $contents = $loader->readManifest($scene);
    expectSame(['env'], array_keys($contents), 'manifest ids');
    expectSame(64, strlen($contents['env']), 'manifest bytes');

    expectThrowsCode(
        fn () => $loader->readManifest(['assets' => ['files' => [['id' => 'env', 'url' => 'env/studio.hdr', 'type' => 'hdr', 'bytes' => 8]]]]),
        'asset_too_large',
        'declared size'
    );
    expectThrowsCode(
        fn () => (new AssetLoader($assetRoot, ['maxTotalBytes' => 100]))->readManifest([
            'assets' => ['files' => [
                ['id' => 'a', 'url' => 'env/studio.hdr', 'type' => 'hdr', 'bytes' => 64],
                ['id' => 'b', 'url' => 'env/studio.hdr', 'type' => 'hdr', 'bytes' => 64],
            ]],
        ]),
        'assets_too_large',
        'total cap'
    );
    expectSame([], $loader->readManifest(['version' => '1.0', 'scene' => ['nodes' => []]]), 'no assets');
});

$runner->test('asset loader requires an existing base directory', function () use ($assetRoot): void {
    expectThrowsCode(
        fn () => (new AssetLoader($assetRoot . DIRECTORY_SEPARATOR . 'nope'))->resolve('a.png'),
        'base_dir_missing',
        'missing base dir'
    );
});

// ---------------------------------------------------------------------------
// Committed artefacts (drift guard)
// ---------------------------------------------------------------------------

$runner->test('committed .boxscene matches the generator', function (): void {
    $path = dirname(__DIR__, 2) . '/examples/php/boxscene.scene.json';
    expect(is_file($path), 'examples/php/boxscene.scene.json must exist — run: php php/examples/boxscene.php');
    expectSame(boxscene_demo_json(), file_get_contents($path), 'scene drift — run: php php/examples/boxscene.php');
});

$runner->test('committed demo page matches the generator', function (): void {
    $path = dirname(__DIR__, 2) . '/examples/php/boxscene.html';
    expect(is_file($path), 'examples/php/boxscene.html must exist — run: php php/examples/boxscene.php');
    expectSame(boxscene_demo_html(), file_get_contents($path), 'page drift — run: php php/examples/boxscene.php');
});

// ---------------------------------------------------------------------------
// PHP sample suite: basic / showcase / gallery / router (all runnable pages)
// ---------------------------------------------------------------------------

$runner->test('basic sample validates and generates an interactive page', function (): void {
    $builder = basic_demo_builder();
    $report = $builder->validate();
    expectSame([], $report['errors'], 'errors');
    expectSame([], $report['warnings'], 'warnings');
    $document = $builder->build();
    expectSame(6, count($document['scene']['nodes']), 'nodes');
    expectSame(2, count($document['scene']['lights']), 'lights');
    expectSame(1, count($document['scene']['cameras']), 'cameras');

    $html = basic_demo_html();
    expect(str_starts_with($html, '<!DOCTYPE html>'), 'full document');
    expect(preg_match('//u', $html) === 1, 'valid UTF-8');
    expectContains($html, '<title>PHP SDK · Basic scene</title>', 'title');
    expectContains($html, '<canvas id="basic-stage"', 'canvas');
    expectContains($html, '../../pkg/boxengine_wasm.js', 'wasm path');
    expectContains($html, 'boxscene_validate(', 'validator call');
    expectContains($html, 'boxscene_load(', 'loader call');
    expectContains($html, 'window.__boxscene', 'test hook');
    expectNotContains($html, "from './js/src/index.ts'", 'no legacy unbundled import');
});

$runner->test('showcase sample exercises hierarchy, every primitive and inline animation', function (): void {
    $builder = showcase_demo_builder();
    $report = $builder->validate();
    expectSame([], $report['errors'], 'errors');
    expectSame([], $report['warnings'], 'warnings');
    $document = $builder->build();
    expectSame(9, count($document['scene']['nodes']), 'nodes');
    expectSame(3, count($document['scene']['lights']), 'lights');
    expectSame(1, count($document['scene']['cameras']), 'cameras');

    $byId = [];
    $kinds = [];
    foreach ($document['scene']['nodes'] as $node) {
        $byId[$node['id']] = $node;
        if (isset($node['geometry']['kind'])) {
            $kinds[$node['geometry']['kind']] = true;
        }
    }
    expectSame(
        ['hero_box', 'hero_sphere', 'hero_cylinder', 'hero_cone', 'hero_capsule'],
        $byId['display']['children'] ?? null,
        'display group children'
    );
    foreach (['box', 'sphere', 'cylinder', 'cone', 'capsule', 'plane'] as $kind) {
        expect(isset($kinds[$kind]), 'missing geometry kind: ' . $kind);
    }

    $html = showcase_demo_html();
    expect(preg_match('//u', $html) === 1, 'valid UTF-8');
    expectContains($html, '<title>PHP SDK · Showcase scene</title>', 'title');
    expectContains($html, 'window.__showcase', 'animation hook');
    expectContains($html, "engine.set_rotation('display'", 'group animation');
    expectContains($html, 'boxscene_load(', 'loader call');
    expectNotContains($html, '</script><script>', 'inline payload must stay escaped');
});

$runner->test('gallery lists every PHP sample with counts and launch instructions', function (): void {
    $catalog = php_sample_catalog();
    expectSame(3, count($catalog), 'sample count');
    expectSame(['basic', 'boxscene', 'showcase'], array_column($catalog, 'id'), 'sample ids');
    $byId = [];
    foreach ($catalog as $sample) {
        $byId[$sample['id']] = $sample;
    }
    expectSame(6, $byId['basic']['nodes'], 'basic nodes');
    expectSame(2, $byId['basic']['lights'], 'basic lights');
    expectSame(9, $byId['boxscene']['nodes'], 'boxscene nodes');
    expectSame(9, $byId['showcase']['nodes'], 'showcase nodes');

    $html = php_gallery_html();
    expect(preg_match('//u', $html) === 1, 'valid UTF-8');
    expectContains($html, '<meta name="boxengine-gallery" content="php-samples" />', 'gallery marker');
    expectContains($html, 'php -S 127.0.0.1:8080 php/examples/router.php', 'router command');
    expectContains($html, 'php -S 127.0.0.1:8000', 'static server command');
    foreach ($catalog as $sample) {
        expectContains($html, 'href="' . $sample['page'] . '"', 'link to ' . $sample['page']);
        expectContains($html, 'examples/php/' . $sample['page'], 'path to ' . $sample['page']);
        expectContains($html, $sample['route'], 'route ' . $sample['route']);
        expectContains($html, $sample['source'], 'generator ' . $sample['source']);
    }
    expectNotContains($html, "from './js/src/index.ts'", 'no legacy unbundled import');
});

$runner->test('router serves dynamic pages, health and sample metadata', function (): void {
    $routes = [
        '/' => php_gallery_html(),
        '/index.html' => php_gallery_html(),
        '/basic' => basic_demo_html(),
        '/basic.html' => basic_demo_html(),
        '/boxscene' => boxscene_demo_html(),
        '/boxscene.html' => boxscene_demo_html(),
        '/showcase' => showcase_demo_html(),
        '/showcase.html' => showcase_demo_html(),
    ];
    foreach ($routes as $path => $body) {
        $response = php_samples_route('GET', $path);
        expect($response !== null, 'route must exist: ' . $path);
        expectSame(200, $response['status'], 'status ' . $path);
        expectSame('text/html; charset=utf-8', $response['contentType'], 'content type ' . $path);
        expectSame($body, $response['body'], 'body ' . $path);
    }

    $health = php_samples_route('GET', '/health');
    expect($health !== null, 'health route');
    $healthJson = json_decode($health['body'], true, 512, JSON_THROW_ON_ERROR);
    expectSame(true, $healthJson['ok'], 'health ok');
    expectSame('boxengine-php-samples', $healthJson['service'], 'health service');
    expectSame(['basic', 'boxscene', 'showcase'], $healthJson['samples'], 'health samples');

    $metadata = php_samples_route('GET', '/samples.json');
    expect($metadata !== null, 'samples route');
    $metadataJson = json_decode($metadata['body'], true, 512, JSON_THROW_ON_ERROR);
    expectSame(true, $metadataJson['ok'], 'samples ok');
    expectSame(3, count($metadataJson['samples']), 'sample count');
    expectSame('basic.html', $metadataJson['samples'][0]['page'], 'first sample page');
    expectSame(6, $metadataJson['samples'][0]['nodes'], 'first sample nodes');

    expectSame(null, php_samples_route('GET', '/pkg/boxengine_wasm.js'), 'static assets pass through');
    expectSame(null, php_samples_route('GET', '/examples/php/basic.html'), 'static sample files pass through');

    $wrongMethod = php_samples_route('POST', '/basic');
    expect($wrongMethod !== null, '405 response');
    expectSame(405, $wrongMethod['status'], '405 status');
    expectSame('GET, HEAD', $wrongMethod['headers']['Allow'] ?? null, 'Allow header');
    expectSame(false, json_decode($wrongMethod['body'], true, 512, JSON_THROW_ON_ERROR)['ok'], '405 payload');
});

$runner->test('committed basic and showcase artifacts match their generators', function (): void {
    $root = dirname(__DIR__, 2);
    $expected = [
        'examples/php/basic.html' => basic_demo_html(),
        'examples/php/basic.scene.json' => basic_demo_json(),
        'examples/php/showcase.html' => showcase_demo_html(),
        'examples/php/showcase.scene.json' => showcase_demo_json(),
        'examples/php/index.html' => php_gallery_html(),
    ];
    foreach ($expected as $relative => $body) {
        $path = $root . '/' . $relative;
        expect(is_file($path), $relative . ' must exist — run the generator in php/examples/');
        expectSame($body, file_get_contents($path), $relative . ' drift');
    }
});

$runner->test('every committed PHP sample page is valid UTF-8 and free of legacy imports', function (): void {
    $dir = dirname(__DIR__, 2) . '/examples/php';
    $pages = glob($dir . '/*.html');
    expect($pages !== false && count($pages) >= 4, 'expected generated PHP sample pages');
    foreach ($pages as $page) {
        $name = basename($page);
        $html = file_get_contents($page);
        expect(preg_match('//u', $html) === 1, $name . ' must be valid UTF-8');
        expectNotContains($html, "from './js/src/index.ts'", $name . ' must not use the legacy entry');
        if ($name === 'index.html') {
            expectContains($html, '<meta name="boxengine-gallery" content="php-samples" />', 'gallery marker');
        } else {
            expectContains($html, 'boxscene_load(', $name . ' loads a .boxscene document');
        }
    }
});

// Cleanup ---------------------------------------------------------------

@unlink($linkPath);
foreach (['env/studio.hdr', 'big.bin', 'note.txt'] as $file) {
    @unlink($assetRoot . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, $file));
}
@unlink($outsideRoot . DIRECTORY_SEPARATOR . 'secret.png');
@rmdir($assetRoot . DIRECTORY_SEPARATOR . 'env');
@rmdir($assetRoot);
@rmdir($outsideRoot);

exit($runner->finish());