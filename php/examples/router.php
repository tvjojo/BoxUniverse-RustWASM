<?php

declare(strict_types=1);

/**
 * Router for the PHP built-in web server.
 *
 * Run from the repository root:
 *
 *   php -S 127.0.0.1:8080 php/examples/router.php
 *
 * Routes:
 *   /, /index.html            sample gallery
 *   /basic, /basic.html       basic generated page
 *   /boxscene, /boxscene.html canonical .boxscene page
 *   /showcase, /showcase.html showcase page with inline animation
 *   /health                   JSON health check
 *   /samples.json             JSON sample catalog
 *
 * Every other path returns false so the built-in server serves the committed
 * static files (for example /pkg/boxengine_wasm.js or /examples/php/basic.html).
 */

require_once __DIR__ . '/gallery.php';

/**
 * Resolve a request to a response, or null when the built-in server should
 * serve the static file as-is.
 *
 * @return array{status: int, contentType: string, headers?: array<string, string>, body: string}|null
 */
function php_samples_route(string $method, string $path): ?array
{
    $method = strtoupper($method);
    $jsonHeaders = ['Cache-Control' => 'no-store'];

    if ($method !== 'GET' && $method !== 'HEAD') {
        if (in_array($path, ['/', '/index.html', '/basic', '/basic.html', '/boxscene', '/boxscene.html', '/showcase', '/showcase.html', '/health', '/samples.json'], true)) {
            return [
                'status' => 405,
                'contentType' => 'application/json; charset=utf-8',
                'headers' => ['Allow' => 'GET, HEAD'] + $jsonHeaders,
                'body' => json_encode(['ok' => false, 'error' => 'method_not_allowed'], JSON_UNESCAPED_SLASHES) . "\n",
            ];
        }
        return null;
    }

    switch ($path) {
        case '/':
        case '/index.html':
            return [
                'status' => 200,
                'contentType' => 'text/html; charset=utf-8',
                'headers' => $jsonHeaders,
                'body' => php_gallery_html(),
            ];
        case '/basic':
        case '/basic.html':
            return [
                'status' => 200,
                'contentType' => 'text/html; charset=utf-8',
                'headers' => $jsonHeaders,
                'body' => basic_demo_html(),
            ];
        case '/boxscene':
        case '/boxscene.html':
            return [
                'status' => 200,
                'contentType' => 'text/html; charset=utf-8',
                'headers' => $jsonHeaders,
                'body' => boxscene_demo_html(),
            ];
        case '/showcase':
        case '/showcase.html':
            return [
                'status' => 200,
                'contentType' => 'text/html; charset=utf-8',
                'headers' => $jsonHeaders,
                'body' => showcase_demo_html(),
            ];
        case '/health':
            $samples = php_sample_catalog();
            return [
                'status' => 200,
                'contentType' => 'application/json; charset=utf-8',
                'headers' => $jsonHeaders,
                'body' => json_encode([
                    'ok' => true,
                    'service' => 'boxengine-php-samples',
                    'php' => PHP_VERSION,
                    'samples' => array_column($samples, 'id'),
                ], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n",
            ];
        case '/samples.json':
            return [
                'status' => 200,
                'contentType' => 'application/json; charset=utf-8',
                'headers' => $jsonHeaders,
                'body' => json_encode([
                    'ok' => true,
                    'samples' => php_sample_catalog(),
                ], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT) . "\n",
            ];
        default:
            return null;
    }
}

if (PHP_SAPI === 'cli-server') {
    $method = (string) ($_SERVER['REQUEST_METHOD'] ?? 'GET');
    $uri = (string) ($_SERVER['REQUEST_URI'] ?? '/');
    $path = parse_url($uri, PHP_URL_PATH);
    if (!is_string($path) || $path === '') {
        $path = '/';
    }
    $response = php_samples_route($method, $path);
    if ($response === null) {
        return false;
    }

    http_response_code($response['status']);
    header('Content-Type: ' . $response['contentType']);
    foreach ($response['headers'] ?? [] as $name => $value) {
        header($name . ': ' . $value);
    }
    if (strtoupper($method) !== 'HEAD') {
        echo $response['body'];
    }
    return true;
}
