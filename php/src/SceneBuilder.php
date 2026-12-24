<?php

declare(strict_types=1);

namespace BoxEngine;

/**
 * Fluent builder for `.boxscene` v1 documents (P2-D2).
 *
 * The output contract is shared with `crates/boxengine-format` (Rust) and
 * `js/src/format/boxscene.ts` (TypeScript); this builder only ever emits
 * fields those validators accept, and {@see SceneBuilder::validate()} re-checks
 * the document with the same error codes before it leaves PHP.
 *
 * ```php
 * $scene = (new SceneBuilder())
 *     ->background('#0b1020')
 *     ->addBox('ground', [24, 0.5, 16], ['position' => [0, -0.25, 0]])
 *     ->addSphere('ball', 0.8, ['position' => [0, 1.6, 0], 'material' => ['color' => '#3aa0ff']])
 *     ->addDirectionalLight('sun', ['position' => [5, 10, 6], 'intensity' => 2.6, 'castShadow' => true])
 *     ->setCamera('main', ['position' => [9, 6, 13], 'target' => [0, 1, 0], 'fov' => 48]);
 * ```
 */
class SceneBuilder
{
    public const VERSION = '1.0';

    private string $generator;
    private ?string $created;
    private ?string $minVersion;
    private ?string $background = null;
    private ?string $environment = null;
    private ?string $baseUrl = null;

    /** @var list<array<string, mixed>> */
    private array $nodes = [];

    /** @var array<string, int> id => offset in $nodes */
    private array $nodeIndex = [];

    /** @var list<array<string, mixed>> */
    private array $lights = [];

    /** @var list<array<string, mixed>> */
    private array $cameras = [];

    /** @var list<array<string, mixed>> */
    private array $files = [];

    /** @var array<string, true> every id seen so far (nodes + lights + cameras) */
    private array $ids = [];

    public function __construct(
        string $generator = 'boxengine-php/1.0',
        ?string $created = null,
        ?string $minVersion = null
    ) {
        $this->generator = $generator;
        $this->created = $created;
        $this->minVersion = $minVersion;
    }

    // ------------------------------------------------------------- scene ----

    public function background(string $hex): self
    {
        $this->background = $hex;
        return $this;
    }

    public function environment(string $url): self
    {
        $this->environment = $url;
        return $this;
    }

    /** Root-relative (`/assets/`) or relative (`assets/`) asset base. */
    public function baseUrl(string $url): self
    {
        $this->baseUrl = $url;
        return $this;
    }

    /**
     * Declare an asset in the manifest. `bytes` / `sha256` are optional but
     * recommended: a missing `bytes` produces an `asset_size_unknown` warning.
     *
     * @param array{id?: string, bytes?: int, sha256?: string} $options
     */
    public function asset(string $url, string $type, array $options = []): self
    {
        $file = [
            'id' => $options['id'] ?? ('asset_' . count($this->files)),
            'url' => $url,
            'type' => $type,
        ];
        if (isset($options['bytes'])) {
            $file['bytes'] = (int) $options['bytes'];
        }
        if (isset($options['sha256'])) {
            $file['sha256'] = (string) $options['sha256'];
        }
        $this->files[] = $file;
        return $this;
    }

    // -------------------------------------------------------------- nodes ----

    /**
     * @param array{position?: array, rotation?: array, scale?: array, parent?: string, visible?: bool} $options
     */
    public function addGroup(string $id, array $options = []): self
    {
        return $this->pushNode($id, 'Group', null, $options);
    }

    /**
     * @param array{0: float, 1: float, 2: float} $params width/height/depth
     * @param array{position?: array, rotation?: array, scale?: array, parent?: string, visible?: bool, material?: array} $options
     */
    public function addBox(string $id, array $params, array $options = []): self
    {
        return $this->pushNode($id, 'Mesh', ['kind' => 'box', 'params' => $params], $options);
    }

    /** @param array{position?: array, rotation?: array, scale?: array, parent?: string, visible?: bool, material?: array} $options */
    public function addSphere(string $id, float $radius, array $options = []): self
    {
        return $this->pushNode($id, 'Mesh', ['kind' => 'sphere', 'params' => [$radius]], $options);
    }

    /** @param array{0: float, 1: float} $params width/depth */
    public function addPlane(string $id, array $params, array $options = []): self
    {
        return $this->pushNode($id, 'Mesh', ['kind' => 'plane', 'params' => $params], $options);
    }

    /** @param array{0: float, 1: float} $params radius/height */
    public function addCylinder(string $id, array $params, array $options = []): self
    {
        return $this->pushNode($id, 'Mesh', ['kind' => 'cylinder', 'params' => $params], $options);
    }

    /** @param array{0: float, 1: float} $params radius/height */
    public function addCone(string $id, array $params, array $options = []): self
    {
        return $this->pushNode($id, 'Mesh', ['kind' => 'cone', 'params' => $params], $options);
    }

    /** @param array{0: float, 1: float} $params radius/total-height */
    public function addCapsule(string $id, array $params, array $options = []): self
    {
        return $this->pushNode($id, 'Mesh', ['kind' => 'capsule', 'params' => $params], $options);
    }

    // ------------------------------------------------------------ lights ----

    /** @param array{color?: string, intensity?: float, position?: array, direction?: array, range?: float, angle?: float, castShadow?: bool} $options */
    public function addDirectionalLight(string $id, array $options = []): self
    {
        return $this->pushLight('directional', $id, $options);
    }

    /** @param array{color?: string, intensity?: float, position?: array, range?: float} $options */
    public function addPointLight(string $id, array $options = []): self
    {
        return $this->pushLight('point', $id, $options);
    }

    /** @param array{color?: string, intensity?: float, position?: array, direction?: array, range?: float, angle?: float} $options */
    public function addSpotLight(string $id, array $options = []): self
    {
        return $this->pushLight('spot', $id, $options);
    }

    // ------------------------------------------------------------ camera ----

    /** @param array{position: array, target: array, fov?: float, near?: float, far?: float} $options */
    public function setCamera(string $id, array $options): self
    {
        $this->reserveId($id, 'cameras');
        $this->cameras[] = [
            'id' => $id,
            'type' => 'perspective',
            'fov' => (float) ($options['fov'] ?? 45.0),
            'near' => (float) ($options['near'] ?? 0.1),
            'far' => (float) ($options['far'] ?? 1000.0),
            'position' => array_values($options['position'] ?? [7.0, 6.0, 12.0]),
            'target' => array_values($options['target'] ?? [0.0, 3.0, 0.0]),
        ];
        return $this;
    }

    // ------------------------------------------------------------- build ----

    /**
     * Resolve parent/child links and return the raw `.boxscene` document.
     *
     * @return array<string, mixed>
     */
    public function build(): array
    {
        $nodes = [];
        foreach ($this->nodes as $node) {
            $nodes[] = $node;
        }

        // Second pass: link children onto their parents (fresh arrays each call).
        foreach ($this->nodes as $node) {
            if (!isset($node['parent'])) {
                continue;
            }
            $parent = $node['parent'];
            $childId = $node['id'];
            foreach ($nodes as $i => $candidate) {
                if ($candidate['id'] === $parent) {
                    $children = $candidate['children'] ?? [];
                    $children[] = $childId;
                    $nodes[$i]['children'] = $children;
                    break;
                }
            }
        }

        // Drop the internal `parent` marker: it is not part of the schema.
        foreach ($nodes as $i => $node) {
            unset($nodes[$i]['parent']);
        }

        $scene = [
            'nodes' => $nodes,
            'lights' => $this->lights,
            'cameras' => $this->cameras,
        ];
        if ($this->background !== null) {
            $scene = ['background' => $this->background] + $scene;
        }
        if ($this->environment !== null) {
            $scene['environment'] = $this->environment;
        }

        $document = ['version' => self::VERSION];
        $meta = ['generator' => $this->generator];
        if ($this->created !== null) {
            $meta['created'] = $this->created;
        }
        $document['meta'] = $meta;
        if ($this->minVersion !== null) {
            $document['engine'] = ['minVersion' => $this->minVersion];
        }
        $document['scene'] = $scene;
        if ($this->baseUrl !== null || $this->files !== []) {
            $document['assets'] = [
                'baseUrl' => $this->baseUrl ?? '',
                'files' => $this->files,
            ];
        }

        return $document;
    }

    /**
     * Structural validation with the shared error codes.
     *
     * PHP is the *generation* side, so this checks what the builder can get
     * wrong (ids, geometry params, colours, asset urls, counts) instead of
     * re-implementing every rule of the Rust/TypeScript validators.
     *
     * @return array{ok: bool, errors: list<array{code: string, path: string, message: string}>, warnings: list<array{code: string, path: string, message: string}>}
     */
    public function validate(): array
    {
        $document = $this->build();
        $errors = [];
        $warnings = [];
        $ids = [];
        /** @var list<array{id: string, map: string, path: string}> $textureRefs */
        $textureRefs = [];

        if (($document['version'] ?? null) !== self::VERSION) {
            $errors[] = self::issue('unsupported_version', '$/version', 'version must be "1.0"');
        }

        $scene = $document['scene'];
        if (count($scene['lights']) > 8) {
            $errors[] = self::issue(
                'too_many_lights',
                '$/scene/lights',
                'scene declares ' . count($scene['lights']) . ' lights, limit is 8'
            );
        }
        if (count($scene['cameras']) > 8) {
            $errors[] = self::issue(
                'too_many_cameras',
                '$/scene/cameras',
                'scene declares ' . count($scene['cameras']) . ' cameras, limit is 8'
            );
        }

        foreach ($scene['nodes'] as $node) {
            $path = '$/scene/nodes/' . $node['id'];
            $code = self::validId($node['id']);
            if ($code !== null) {
                $errors[] = self::issue($code, $path . '/id', 'invalid id "' . $node['id'] . '"');
                continue;
            }
            if (isset($ids[$node['id']])) {
                $errors[] = self::issue('duplicate_id', $path . '/id', 'duplicate id "' . $node['id'] . '"');
            }
            $ids[$node['id']] = true;

            if ($node['type'] === 'Mesh') {
                if (!isset($node['geometry'])) {
                    $errors[] = self::issue('missing_geometry', $path . '/geometry', "a Mesh node requires 'geometry'");
                } else {
                    $errors = array_merge($errors, self::validateGeometry($node['geometry'], $path));
                }
                if (isset($node['material']['color']) && self::hexToRgb($node['material']['color']) === null) {
                    $errors[] = self::issue('invalid_color', $path . '/material/color', 'invalid colour "' . $node['material']['color'] . '"');
                }
            }
            if (isset($node['castShadow']) && !is_bool($node['castShadow'])) {
                $errors[] = self::issue('invalid_field_type', $path . '/castShadow', "'node.castShadow' must be a boolean");
            }
            if (isset($node['receiveShadow'])) {
                if (!is_bool($node['receiveShadow'])) {
                    $errors[] = self::issue('invalid_field_type', $path . '/receiveShadow', "'node.receiveShadow' must be a boolean");
                } else {
                    $warnings[] = self::issue(
                        'shadow_flags_ignored',
                        $path . '/receiveShadow',
                        "'node.receiveShadow' accepted but ignored in v1 (shadow maps are light-level)"
                    );
                }
            }
            if (isset($node['visible']) && !is_bool($node['visible'])) {
                $errors[] = self::issue('invalid_visible', $path . '/visible', "'node.visible' must be a boolean");
            }
            if (isset($node['material']['alphaTest'])) {
                $alphaTest = $node['material']['alphaTest'];
                if (!is_numeric($alphaTest) || $alphaTest < 0 || $alphaTest > 1) {
                    $errors[] = self::issue('invalid_material', $path . '/material/alphaTest', "'material.alphaTest' must be a number in 0..=1");
                }
            }
            if (isset($node['material']['map'])) {
                $map = $node['material']['map'];
                if (!is_string($map)) {
                    $errors[] = self::issue('invalid_texture', $path . '/material/map', "'material.map' must be an asset id string");
                } elseif (($code = self::validId($map)) !== null) {
                    $errors[] = self::issue('invalid_texture', $path . '/material/map', 'invalid texture asset id "' . $map . '"');
                } else {
                    $textureRefs[] = ['id' => $node['id'], 'map' => $map, 'path' => $path . '/material/map'];
                }
            }
            foreach (['uvRepeat', 'uvOffset', 'uvCenter'] as $uvKey) {
                if (!isset($node['material'][$uvKey])) {
                    continue;
                }
                $uv = $node['material'][$uvKey];
                $ok = is_array($uv)
                    && count($uv) === 2
                    && is_numeric($uv[0] ?? null)
                    && is_numeric($uv[1] ?? null)
                    && is_finite((float) $uv[0])
                    && is_finite((float) $uv[1]);
                if (!$ok) {
                    $errors[] = self::issue('invalid_texture', $path . '/material/' . $uvKey, "'material." . $uvKey . "' must be an array of 2 finite numbers");
                }
            }
            if (isset($node['material']['uvRotation'])) {
                $rotation = $node['material']['uvRotation'];
                if (!is_numeric($rotation) || !is_finite((float) $rotation)) {
                    $errors[] = self::issue('invalid_texture', $path . '/material/uvRotation', "'material.uvRotation' must be a finite number (radians)");
                }
            }
        }

        foreach ($scene['lights'] as $light) {
            $path = '$/scene/lights/' . $light['id'];
            $code = self::validId($light['id']);
            if ($code !== null) {
                $errors[] = self::issue($code, $path . '/id', 'invalid id "' . $light['id'] . '"');
                continue;
            }
            if (isset($ids[$light['id']])) {
                $errors[] = self::issue('duplicate_id', $path . '/id', 'duplicate id "' . $light['id'] . '"');
            }
            $ids[$light['id']] = true;
            if (!in_array($light['type'], ['directional', 'point', 'spot', 'hemisphere'], true)) {
                $errors[] = self::issue('invalid_light_type', $path . '/type', 'unknown light type "' . $light['type'] . '"');
            }
            if (self::hexToRgb($light['color']) === null) {
                $errors[] = self::issue('invalid_color', $path . '/color', 'light colour must be a hex string');
            }
        }

        foreach ($scene['cameras'] as $camera) {
            $path = '$/scene/cameras/' . $camera['id'];
            $code = self::validId($camera['id']);
            if ($code !== null) {
                $errors[] = self::issue($code, $path . '/id', 'invalid id "' . $camera['id'] . '"');
                continue;
            }
            if (isset($ids[$camera['id']])) {
                $errors[] = self::issue('duplicate_id', $path . '/id', 'duplicate id "' . $camera['id'] . '"');
            }
            $ids[$camera['id']] = true;
            $distance = 0.0;
            for ($i = 0; $i < 3; $i++) {
                $distance += ((float) $camera['position'][$i] - (float) $camera['target'][$i]) ** 2;
            }
            if ($distance < 1.0e-8) {
                $errors[] = self::issue('invalid_field_type', $path . '/position', 'camera position and target must differ');
            }
            if ($camera['fov'] <= 0 || $camera['fov'] >= 180) {
                $errors[] = self::issue('invalid_field_type', $path . '/fov', "'camera.fov' must be in (0, 180)");
            }
            if ($camera['far'] <= $camera['near']) {
                $errors[] = self::issue('invalid_field_type', $path . '/near', "'camera.far' must be greater than 'near'");
            }
        }

        if ($this->environment !== null && self::unsafeUrl($this->environment) !== null) {
            $errors[] = self::issue('unsafe_asset_url', '$/scene/environment', 'unsafe environment url "' . $this->environment . '"');
        } elseif ($this->environment !== null) {
            $warnings[] = self::issue(
                'environment_unsupported',
                '$/scene/environment',
                'environment maps are not rendered in v1'
            );
        }

        $assetTypes = [];
        if (isset($document['assets'])) {
            if ($document['assets']['baseUrl'] !== '' && self::unsafeBaseUrl($document['assets']['baseUrl']) !== null) {
                $errors[] = self::issue('unsafe_asset_url', '$/assets/baseUrl', 'unsafe baseUrl "' . $document['assets']['baseUrl'] . '"');
            }
            $total = 0;
            $assetIds = [];
            foreach ($document['assets']['files'] as $file) {
                $path = '$/assets/files/' . $file['id'];
                $code = self::validId($file['id']);
                if ($code !== null) {
                    $errors[] = self::issue($code, $path . '/id', 'invalid asset id "' . $file['id'] . '"');
                } elseif (isset($assetIds[$file['id']])) {
                    $errors[] = self::issue('duplicate_asset_id', $path . '/id', 'duplicate asset id "' . $file['id'] . '"');
                }
                $assetIds[$file['id']] = true;
                $assetTypes[$file['id']] = $file['type'];

                $unsafe = self::unsafeUrl($file['url']);
                if ($unsafe !== null) {
                    $errors[] = self::issue($unsafe, $path . '/url', 'unsafe asset url "' . $file['url'] . '"');
                }
                if (!in_array($file['type'], ['glb', 'gltf', 'png', 'jpg', 'jpeg', 'ktx2', 'bin', 'hdr', 'json', 'wasm'], true)) {
                    $errors[] = self::issue('unsupported_asset_type', $path . '/type', 'unsupported asset type "' . $file['type'] . '"');
                }
                if (!isset($file['bytes'])) {
                    $warnings[] = self::issue('asset_size_unknown', $path . '/bytes', "asset does not declare 'bytes'");
                } elseif ($file['bytes'] > 67108864) {
                    $errors[] = self::issue('asset_too_large', $path . '/bytes', 'asset declares ' . $file['bytes'] . ' bytes, per-file cap is 67108864');
                } else {
                    $total += $file['bytes'];
                }
                if (isset($file['sha256']) && !preg_match('/^[0-9a-f]{64}$/i', $file['sha256'])) {
                    $errors[] = self::issue('invalid_sha256', $path . '/sha256', "'asset.sha256' must be a 64-char hex string");
                }
            }
            if ($total > 268435456) {
                $errors[] = self::issue('assets_too_large', '$/assets/files', 'declared asset total ' . $total . ' bytes exceeds cap 268435456');
            }
        }
        foreach ($textureRefs as $ref) {
            $map = $ref['map'];
            if (!isset($assetTypes[$map])) {
                $errors[] = self::issue('unknown_asset', $ref['path'], 'texture asset "' . $map . '" is not declared in assets.files');
            } elseif (!in_array($assetTypes[$map], ['png', 'jpg', 'jpeg'], true)) {
                $errors[] = self::issue(
                    'invalid_texture',
                    $ref['path'],
                    'asset "' . $map . '" has type "' . $assetTypes[$map] . '"; material.map requires png, jpg or jpeg'
                );
            }
        }

        return ['ok' => $errors === [], 'errors' => $errors, 'warnings' => $warnings];
    }

    /**
     * Validate and return the document, or throw {@see BoxSceneException}.
     *
     * @return array<string, mixed>
     */
    public function buildValidated(): array
    {
        $report = $this->validate();
        if (!$report['ok']) {
            $summary = [];
            foreach (array_slice($report['errors'], 0, 5) as $issue) {
                $summary[] = $issue['path'] . ': ' . $issue['message'];
            }
            throw new BoxSceneException('invalid .boxscene: ' . implode('; ', $summary), $report['errors']);
        }
        return $this->build();
    }

    /**
     * Canonical pretty JSON (trailing newline) — byte-stable for the drift test.
     */
    public function toJson(bool $pretty = true): string
    {
        $flags = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;
        if ($pretty) {
            $flags |= JSON_PRETTY_PRINT;
        }
        $json = json_encode($this->buildValidated(), $flags);
        if ($json === false) {
            throw new BoxSceneException('failed to encode .boxscene: ' . json_last_error_msg());
        }
        return $pretty ? $json . "\n" : $json;
    }

    /** @return list<array<string, mixed>> */
    public function getNodes(): array
    {
        $document = $this->build();
        return $document['scene']['nodes'];
    }

    /** @return list<array<string, mixed>> */
    public function getLights(): array
    {
        return $this->lights;
    }

    /** @return list<array<string, mixed>> */
    public function getCameras(): array
    {
        return $this->cameras;
    }

    /** @return list<array<string, mixed>> */
    public function getFiles(): array
    {
        return $this->files;
    }

    // ------------------------------------------------------------ private ----

    /**
     * @param array{position?: array, rotation?: array, scale?: array, parent?: string, visible?: bool, material?: array} $options
     */
    private function pushNode(string $id, string $type, ?array $geometry, array $options): self
    {
        $this->reserveId($id, 'nodes');

        $parent = null;
        if (isset($options['parent'])) {
            $parent = (string) $options['parent'];
            if (!isset($this->nodeIndex[$parent])) {
                throw new BoxSceneException(
                    'node "' . $id . '" references unknown parent "' . $parent . '"',
                    [self::issue('unknown_child', '$/scene/nodes/' . $id . '/parent', 'parent "' . $parent . '" does not name any node')]
                );
            }
        }

        $node = ['id' => $id, 'type' => $type];

        $transform = [];
        if (isset($options['position'])) {
            $transform['position'] = array_values($options['position']);
        }
        if (isset($options['rotation'])) {
            $transform['rotation'] = array_values($options['rotation']);
        }
        if (isset($options['scale'])) {
            $transform['scale'] = array_values($options['scale']);
        }
        if ($transform !== []) {
            $node['transform'] = $transform;
        }
        if ($geometry !== null) {
            $node['geometry'] = $geometry;
        }
        if (isset($options['material'])) {
            $node['material'] = self::materialDefaults($options['material']);
        }
        if (isset($options['visible']) && $options['visible'] === false) {
            $node['visible'] = false;
        }
        if (isset($options['castShadow'])) {
            $node['castShadow'] = (bool) $options['castShadow'];
        }
        if ($parent !== null) {
            $node['parent'] = $parent;
        }

        $this->nodeIndex[$id] = count($this->nodes);
        $this->nodes[] = $node;
        return $this;
    }

    /** @param array<string, mixed> $options */
    private function pushLight(string $type, string $id, array $options): self
    {
        $this->reserveId($id, 'lights');

        $light = [
            'id' => $id,
            'type' => $type,
            'color' => (string) ($options['color'] ?? '#ffffff'),
            'intensity' => (float) ($options['intensity'] ?? 1.0),
            'position' => array_values($options['position'] ?? [0.0, 0.0, 0.0]),
        ];
        if (isset($options['direction'])) {
            $light['direction'] = array_values($options['direction']);
        }
        if (isset($options['range'])) {
            $light['range'] = (float) $options['range'];
        }
        if (isset($options['angle'])) {
            $light['angle'] = (float) $options['angle'];
        }
        if (!empty($options['castShadow'])) {
            $light['castShadow'] = true;
        }
        $this->lights[] = $light;
        return $this;
    }

    private function reserveId(string $id, string $scope): void
    {
        $code = self::validId($id);
        if ($code !== null) {
            throw new BoxSceneException(
                'invalid id "' . $id . '"',
                [self::issue($code, '$/scene/' . $scope . '/' . $id . '/id', 'invalid id "' . $id . '"')]
            );
        }
        if (isset($this->ids[$id])) {
            throw new BoxSceneException(
                'duplicate id "' . $id . '" across nodes, lights or cameras',
                [self::issue('duplicate_id', '$/scene/' . $scope . '/' . $id . '/id', 'duplicate id "' . $id . '"')]
            );
        }
        $this->ids[$id] = true;
    }

    /** @param array<string, mixed> $material @return array<string, mixed> */
    private static function materialDefaults(array $material): array
    {
        $out = [
            'kind' => (string) ($material['kind'] ?? 'standard'),
            'color' => (string) ($material['color'] ?? '#ffffff'),
            'opacity' => (float) ($material['opacity'] ?? 1.0),
            'roughness' => (float) ($material['roughness'] ?? 0.8),
            'metalness' => (float) ($material['metalness'] ?? 0.0),
            'emissive' => (string) ($material['emissive'] ?? '#000000'),
        ];
        if (isset($material['alphaTest'])) {
            $out['alphaTest'] = (float) $material['alphaTest'];
        }
        if (isset($material['map'])) {
            $out['map'] = (string) $material['map'];
        }
        if (isset($material['uvRepeat'])) {
            $out['uvRepeat'] = array_values($material['uvRepeat']);
        }
        if (isset($material['uvOffset'])) {
            $out['uvOffset'] = array_values($material['uvOffset']);
        }
        if (isset($material['uvRotation'])) {
            $out['uvRotation'] = (float) $material['uvRotation'];
        }
        if (isset($material['uvCenter'])) {
            $out['uvCenter'] = array_values($material['uvCenter']);
        }
        return $out;
    }

    /**
     * @param array{kind: string, params: array<int, float>} $geometry
     * @return list<array{code: string, path: string, message: string}>
     */
    private static function validateGeometry(array $geometry, string $nodePath): array
    {
        $errors = [];
        $path = $nodePath . '/geometry/params';
        $expected = [
            'box' => 3,
            'sphere' => 1,
            'plane' => 2,
            'cylinder' => 2,
            'cone' => 2,
            'capsule' => 2,
        ];
        $kind = (string) $geometry['kind'];
        if (!isset($expected[$kind])) {
            return [self::issue('unsupported_geometry', $nodePath . '/geometry/kind', 'unsupported geometry kind "' . $kind . '"')];
        }
        $params = $geometry['params'];
        if (count($params) !== $expected[$kind]) {
            return [self::issue(
                'invalid_geometry_params',
                $path,
                'geometry "' . $kind . '" expects ' . $expected[$kind] . ' param(s), got ' . count($params)
            )];
        }
        foreach ($params as $param) {
            if (!is_numeric($param) || !is_finite((float) $param) || (float) $param <= 0) {
                return [self::issue('invalid_geometry_params', $path, 'geometry params must be positive finite numbers')];
            }
        }
        if ($kind === 'capsule' && (float) $params[1] < (float) $params[0] * 2) {
            $errors[] = self::issue('invalid_geometry_params', $path, 'capsule height must be >= 2 * radius');
        }
        return $errors;
    }

    /** @return string|null error code when the id is invalid */
    public static function validId(string $id): ?string
    {
        if ($id === '' || strlen($id) > 64 || $id === '.' || $id === '..') {
            return 'invalid_id';
        }
        if (!preg_match('/^[A-Za-z0-9_][A-Za-z0-9_.:-]*$/', $id)) {
            return 'invalid_id';
        }
        return null;
    }

    /** @return array{0: float, 1: float, 2: float}|null */
    public static function hexToRgb(string $hex): ?array
    {
        if (!preg_match('/^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/', $hex)) {
            return null;
        }
        $body = substr($hex, 1);
        if (strlen($body) === 3) {
            $r = hexdec($body[0] . $body[0]);
            $g = hexdec($body[1] . $body[1]);
            $b = hexdec($body[2] . $body[2]);
        } else {
            $r = hexdec(substr($body, 0, 2));
            $g = hexdec(substr($body, 2, 2));
            $b = hexdec(substr($body, 4, 2));
        }
        return [$r / 255, $g / 255, $b / 255];
    }

    /**
     * Shared url safety rules (mirrors `unsafeAssetUrl` in Rust / TypeScript):
     * relative only, no traversal (raw or percent-encoded), no schemes,
     * no backslashes, no control characters.
     */
    public static function unsafeUrl(string $url): ?string
    {
        if ($url === '' || strlen($url) > 256) {
            return 'invalid_asset_url';
        }
        if (self::hasUnsafeCharacter($url)) {
            return 'unsafe_asset_url';
        }
        if (str_contains($url, ':') || str_starts_with($url, '//')) {
            return 'unsafe_asset_url';
        }
        $decoded = rawurldecode($url);
        if (self::hasUnsafeCharacter($decoded)) {
            return 'unsafe_asset_url';
        }
        foreach (explode('/', $decoded) as $segment) {
            if ($segment === '..' || $segment === '.') {
                return 'unsafe_asset_url';
            }
        }
        if (str_contains($decoded, '//')) {
            return 'unsafe_asset_url';
        }
        // Asset file urls stay relative to baseUrl.
        if (str_starts_with($url, '/')) {
            return 'unsafe_asset_url';
        }
        return null;
    }

    /** `baseUrl` may be root-relative (`/assets/`) for web deployment. */
    public static function unsafeBaseUrl(string $url): ?string
    {
        if ($url === '' || strlen($url) > 512) {
            return 'invalid_asset_url';
        }
        if (self::hasUnsafeCharacter($url)) {
            return 'unsafe_asset_url';
        }
        if (str_contains($url, ':') || str_starts_with($url, '//')) {
            return 'unsafe_asset_url';
        }
        $decoded = rawurldecode($url);
        foreach (explode('/', $decoded) as $segment) {
            if ($segment === '..' || $segment === '.') {
                return 'unsafe_asset_url';
            }
        }
        if (str_contains($decoded, '//')) {
            return 'unsafe_asset_url';
        }
        return null;
    }

    private static function hasUnsafeCharacter(string $value): bool
    {
        for ($i = 0, $n = strlen($value); $i < $n; $i++) {
            $ord = ord($value[$i]);
            if ($ord < 0x20 || $ord === 0x7f || $value[$i] === '\\') {
                return true;
            }
        }
        return false;
    }

    /**
     * @param array{code: string, path: string, message: string} $issue
     * @return array{code: string, path: string, message: string}
     */
    private static function issue(string $code, string $path, string $message): array
    {
        return ['code' => $code, 'path' => $path, 'message' => $message];
    }
}