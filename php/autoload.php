<?php

declare(strict_types=1);

/**
 * Dependency-free PSR-4 style autoloader for the BoxEngine PHP SDK.
 *
 * Composer users get the same mapping from `composer.json` (`BoxEngine\` →
 * `src/`); this file exists so the SDK, its examples and its tests run with a
 * plain `php` binary and no `vendor/` directory.
 */

spl_autoload_register(static function (string $class): void {
    $prefix = 'BoxEngine\\';
    if (!str_starts_with($class, $prefix)) {
        return;
    }
    $relative = substr($class, strlen($prefix));
    $file = __DIR__ . '/src/' . str_replace('\\', '/', $relative) . '.php';
    if (is_file($file)) {
        require $file;
    }
});