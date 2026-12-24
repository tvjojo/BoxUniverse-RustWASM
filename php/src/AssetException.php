<?php

declare(strict_types=1);

namespace BoxEngine;

/**
 * Raised by {@see AssetLoader} when a `.boxscene` asset reference breaks the
 * security policy: traversal, schemes, size caps, allowlists.
 *
 * `code()` mirrors the shared vocabulary used by the Rust and TypeScript
 * validators so tooling can react to the same string everywhere.
 */
class AssetException extends \RuntimeException
{
    private string $errorCode;
    private string $url;

    public function __construct(string $code, string $url, string $message)
    {
        parent::__construct($message);
        $this->errorCode = $code;
        $this->url = $url;
    }

    public function code(): string
    {
        return $this->errorCode;
    }

    public function url(): string
    {
        return $this->url;
    }
}