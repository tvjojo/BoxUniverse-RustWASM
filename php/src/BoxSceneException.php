<?php

declare(strict_types=1);

namespace BoxEngine;

/**
 * Raised when a builder or page generator would produce an invalid
 * `.boxscene` document (or unsafe HTML).
 *
 * `issues()` carries the structured `code` / `path` / `message` triples that
 * mirror the Rust (`boxengine-format`) and TypeScript (`boxscene.ts`)
 * validators.
 */
class BoxSceneException extends \RuntimeException
{
    /** @var list<array{code: string, path: string, message: string}> */
    private array $issues;

    /**
     * @param list<array{code: string, path: string, message: string}> $issues
     */
    public function __construct(string $message, array $issues = [])
    {
        parent::__construct($message);
        $this->issues = $issues;
    }

    /**
     * @return list<array{code: string, path: string, message: string}>
     */
    public function issues(): array
    {
        return $this->issues;
    }
}