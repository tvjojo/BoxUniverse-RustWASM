<?php

declare(strict_types=1);

namespace BoxEngine\Math;

/**
 * RGBA Color
 */
class Color
{
    public float $r;
    public float $g;
    public float $b;
    public float $a;

    public function __construct(float $r = 1, float $g = 1, float $b = 1, float $a = 1)
    {
        $this->r = $r;
        $this->g = $g;
        $this->b = $b;
        $this->a = $a;
    }

    /**
     * Create from hex value
     */
    public static function fromHex(int $hex): self
    {
        return new self(
            (($hex >> 16) & 0xFF) / 255,
            (($hex >> 8) & 0xFF) / 255,
            ($hex & 0xFF) / 255,
            1.0
        );
    }

    /**
     * Create from hex string
     */
    public static function fromHexString(string $hex): self
    {
        $hex = ltrim($hex, '#');
        return self::fromHex(hexdec($hex));
    }

    /**
     * Convert to hex value
     */
    public function toHex(): int
    {
        return (int)(
            (round($this->r * 255) << 16) |
            (round($this->g * 255) << 8) |
            round($this->b * 255)
        );
    }

    /**
     * Convert to hex string
     */
    public function toHexString(): string
    {
        return sprintf('#%06x', $this->toHex());
    }

    /**
     * Convert to array
     */
    public function toArray(): array
    {
        return [$this->r, $this->g, $this->b, $this->a];
    }

    /**
     * Linear interpolation
     */
    public function lerp(Color $other, float $t): self
    {
        return new self(
            $this->r + ($other->r - $this->r) * $t,
            $this->g + ($other->g - $this->g) * $t,
            $this->b + ($other->b - $this->b) * $t,
            $this->a + ($other->a - $this->a) * $t
        );
    }

    public static function white(): self { return new self(1, 1, 1, 1); }
    public static function black(): self { return new self(0, 0, 0, 1); }
    public static function red(): self { return new self(1, 0, 0, 1); }
    public static function green(): self { return new self(0, 1, 0, 1); }
    public static function blue(): self { return new self(0, 0, 1, 1); }
    public static function yellow(): self { return new self(1, 1, 0, 1); }
    public static function cyan(): self { return new self(0, 1, 1, 1); }
    public static function magenta(): self { return new self(1, 0, 1, 1); }

    public function __toString(): string
    {
        return sprintf('Color(%.2f, %.2f, %.2f, %.2f)', $this->r, $this->g, $this->b, $this->a);
    }
}
