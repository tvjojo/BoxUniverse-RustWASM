<?php

declare(strict_types=1);

namespace BoxEngine;

/**
 * Server-side asset loader with a strict security policy (P2-D4).
 *
 * PHP is the trust boundary, so the loader only ever reads **local files**
 * inside a configured base directory:
 *
 *   - **path** — urls must be relative, without traversal (raw or
 *     percent-encoded), schemes, backslashes or control characters; resolved
 *     paths (and symlinks) must stay inside the base directory;
 *   - **size** — the per-file cap is checked from `filesize()` *before* reading
 *     and again from the returned string, plus a manifest-wide total cap;
 *   - **timeout / SSRF** — remote urls are rejected outright
 *     (`remote_blocked`), so PHP has no network surface to time out on.
 *
 * The same codes are produced by `js/src/node/assets.ts` for Node tooling.
 */
class AssetLoader
{
    public const DEFAULT_EXTENSIONS = [
        'glb', 'gltf', 'png', 'jpg', 'jpeg', 'ktx2', 'bin', 'hdr', 'json', 'wasm',
    ];

    private string $baseDir;
    private int $maxBytes;
    private int $maxTotalBytes;
    /** @var list<string> */
    private array $allowedExtensions;

    /**
     * @param array<string, mixed> $options maxBytes / maxTotalBytes / allowedExtensions
     */
    public function __construct(string $baseDir, array $options = [])
    {
        $this->baseDir = rtrim($baseDir, "/\\");
        $this->maxBytes = (int) ($options['maxBytes'] ?? 67108864); // 64 MiB
        $this->maxTotalBytes = (int) ($options['maxTotalBytes'] ?? 268435456); // 256 MiB
        $this->allowedExtensions = array_map(
            'strtolower',
            $options['allowedExtensions'] ?? self::DEFAULT_EXTENSIONS
        );
    }

    public function baseDir(): string
    {
        return $this->baseDir;
    }

    /**
     * Resolve an asset url to an absolute path inside the base directory.
     *
     * @throws AssetException with a structured `code`
     */
    public function resolve(string $url): string
    {
        if (preg_match('#^[a-z][a-z0-9+.\-]*://#i', $url)) {
            throw new AssetException(
                'remote_blocked',
                $url,
                'remote assets are rejected by the PHP loader: ' . $url
            );
        }

        $code = SceneBuilder::unsafeUrl($url);
        if ($code !== null) {
            throw new AssetException($code, $url, 'unsafe asset url "' . $url . '" (' . $code . ')');
        }

        $realBase = realpath($this->baseDir);
        if ($realBase === false) {
            throw new AssetException('base_dir_missing', $url, 'base directory "' . $this->baseDir . '" does not exist');
        }

        $relative = str_starts_with($url, './') ? substr($url, 2) : $url;
        $candidate = $realBase . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, $relative);

        $real = realpath($candidate);
        if ($real === false) {
            // Not created yet: report the lexical path, the read will fail later.
            return $candidate;
        }
        if ($real !== $realBase && !str_starts_with($real, $realBase . DIRECTORY_SEPARATOR)) {
            throw new AssetException(
                'unsafe_asset_url',
                $url,
                'resolved path "' . $real . '" escapes base directory "' . $realBase . '"'
            );
        }
        return $real;
    }

    /**
     * Read a local asset after enforcing path, extension and size policy.
     *
     * @throws AssetException
     */
    public function read(string $url): string
    {
        $this->assertAllowedExtension($url);
        $path = $this->resolve($url);

        if (!is_file($path)) {
            throw new AssetException('asset_missing', $url, 'asset "' . $path . '" does not exist');
        }

        $size = filesize($path);
        if ($size === false) {
            throw new AssetException('asset_missing', $url, 'asset "' . $path . '" has no readable size');
        }
        if ($size > $this->maxBytes) {
            throw new AssetException(
                'asset_too_large',
                $url,
                'asset is ' . $size . ' bytes, cap is ' . $this->maxBytes
            );
        }

        $contents = file_get_contents($path);
        if ($contents === false) {
            throw new AssetException('asset_missing', $url, 'failed to read "' . $path . '"');
        }
        if (strlen($contents) > $this->maxBytes) {
            throw new AssetException(
                'asset_too_large',
                $url,
                'asset grew to ' . strlen($contents) . ' bytes during read, cap is ' . $this->maxBytes
            );
        }
        return $contents;
    }

    /**
     * Size of a local asset without reading it.
     *
     * @throws AssetException
     */
    public function size(string $url): int
    {
        $this->assertAllowedExtension($url);
        $path = $this->resolve($url);
        if (!is_file($path)) {
            throw new AssetException('asset_missing', $url, 'asset "' . $path . '" does not exist');
        }
        $size = filesize($path);
        if ($size === false) {
            throw new AssetException('asset_missing', $url, 'asset "' . $path . '" has no readable size');
        }
        if ($size > $this->maxBytes) {
            throw new AssetException('asset_too_large', $url, 'asset is ' . $size . ' bytes, cap is ' . $this->maxBytes);
        }
        return $size;
    }

    /**
     * Read every file of a `.boxscene` manifest, enforcing declared sizes and
     * the manifest-wide total cap.
     *
     * @param array<string, mixed> $scene a `.boxscene` document
     * @return array<string, string> asset id => contents
     *
     * @throws AssetException
     */
    public function readManifest(array $scene): array
    {
        $files = $scene['assets']['files'] ?? [];
        if (!is_array($files) || $files === []) {
            return [];
        }

        $out = [];
        $total = 0;
        foreach ($files as $file) {
            $url = (string) ($file['url'] ?? '');
            $id = (string) ($file['id'] ?? '');
            $contents = $this->read($url);

            if (isset($file['bytes']) && strlen($contents) > (int) $file['bytes']) {
                throw new AssetException(
                    'asset_too_large',
                    $url,
                    'asset is ' . strlen($contents) . ' bytes but the manifest declares ' . (int) $file['bytes']
                );
            }
            $total += strlen($contents);
            if ($total > $this->maxTotalBytes) {
                throw new AssetException(
                    'assets_too_large',
                    $url,
                    'manifest total ' . $total . ' bytes exceeds cap ' . $this->maxTotalBytes
                );
            }
            $out[$id] = $contents;
        }
        return $out;
    }

    private function assertAllowedExtension(string $url): void
    {
        $path = parse_url($url, PHP_URL_PATH) ?: $url;
        $extension = strtolower(pathinfo($path, PATHINFO_EXTENSION));
        if (!in_array($extension, $this->allowedExtensions, true)) {
            throw new AssetException(
                'unsupported_asset_type',
                $url,
                'asset extension "' . ($extension !== '' ? $extension : '(none)') . '" is not in the allowlist'
            );
        }
    }
}