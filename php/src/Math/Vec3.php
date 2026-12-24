<?php

declare(strict_types=1);

namespace BoxEngine\Math;

/**
 * 3D Vector
 */
class Vec3
{
    public float $x;
    public float $y;
    public float $z;

    public function __construct(float $x = 0, float $y = 0, float $z = 0)
    {
        $this->x = $x;
        $this->y = $y;
        $this->z = $z;
    }

    /**
     * Create from array
     */
    public static function fromArray(array $arr): self
    {
        return new self(
            $arr[0] ?? 0,
            $arr[1] ?? 0,
            $arr[2] ?? 0
        );
    }

    /**
     * Convert to array
     */
    public function toArray(): array
    {
        return [$this->x, $this->y, $this->z];
    }

    /**
     * Add another vector
     */
    public function add(Vec3 $other): self
    {
        return new self(
            $this->x + $other->x,
            $this->y + $other->y,
            $this->z + $other->z
        );
    }

    /**
     * Subtract another vector
     */
    public function subtract(Vec3 $other): self
    {
        return new self(
            $this->x - $other->x,
            $this->y - $other->y,
            $this->z - $other->z
        );
    }

    /**
     * Multiply by scalar
     */
    public function multiply(float $scalar): self
    {
        return new self(
            $this->x * $scalar,
            $this->y * $scalar,
            $this->z * $scalar
        );
    }

    /**
     * Get length
     */
    public function length(): float
    {
        return sqrt($this->x ** 2 + $this->y ** 2 + $this->z ** 2);
    }

    /**
     * Normalize
     */
    public function normalize(): self
    {
        $len = $this->length();
        if ($len === 0) {
            return new self(0, 0, 0);
        }
        return $this->multiply(1.0 / $len);
    }

    /**
     * Dot product
     */
    public function dot(Vec3 $other): float
    {
        return $this->x * $other->x + $this->y * $other->y + $this->z * $other->z;
    }

    /**
     * Cross product
     */
    public function cross(Vec3 $other): self
    {
        return new self(
            $this->y * $other->z - $this->z * $other->y,
            $this->z * $other->x - $this->x * $other->z,
            $this->x * $other->y - $this->y * $other->x
        );
    }

    /**
     * Distance to another vector
     */
    public function distanceTo(Vec3 $other): float
    {
        return $this->subtract($other)->length();
    }

    /**
     * Linear interpolation
     */
    public function lerp(Vec3 $other, float $t): self
    {
        return new self(
            $this->x + ($other->x - $this->x) * $t,
            $this->y + ($other->y - $this->y) * $t,
            $this->z + ($other->z - $this->z) * $t
        );
    }

    /**
     * Create zero vector
     */
    public static function zero(): self
    {
        return new self(0, 0, 0);
    }

    /**
     * Create one vector
     */
    public static function one(): self
    {
        return new self(1, 1, 1);
    }

    /**
     * Create up vector
     */
    public static function up(): self
    {
        return new self(0, 1, 0);
    }

    /**
     * Create forward vector
     */
    public static function forward(): self
    {
        return new self(0, 0, 1);
    }

    /**
     * Create right vector
     */
    public static function right(): self
    {
        return new self(1, 0, 0);
    }

    public function __toString(): string
    {
        return sprintf('Vec3(%.2f, %.2f, %.2f)', $this->x, $this->y, $this->z);
    }
}
