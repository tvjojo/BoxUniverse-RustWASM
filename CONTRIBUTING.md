# Contributing to BoxUniverse-RustWASM

Thank you for your interest in contributing to BoxUniverse-RustWASM! This document provides guidelines and information for contributors.

## Table of Contents

- [Code of Conduct](#code-of-conduct)
- [Getting Started](#getting-started)
- [Development Setup](#development-setup)
- [Making Changes](#making-changes)
- [Testing](#testing)
- [Submitting Changes](#submitting-changes)
- [Style Guidelines](#style-guidelines)
- [Community](#community)

## Code of Conduct

Please read and follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Getting Started

1. Fork the repository
2. Clone your fork
3. Create a new branch for your feature/fix
4. Make your changes
5. Test your changes
6. Submit a pull request

## Development Setup

### Prerequisites

- Rust 1.75+
- wasm-pack
- Node.js 18+
- Git

### Setup Steps

```bash
# Clone the repository
git clone https://github.com/your-username/BoxUniverse-RustWASM.git
cd BoxUniverse-RustWASM

# Install dependencies
cargo build
cd js && npm install && cd ..

# Run tests
cargo test

# Build the project
./build.sh  # Linux/macOS
build.bat   # Windows
```

## Making Changes

### Branch Naming

Use descriptive branch names:
- `feature/add-webgpu-backend`
- `fix/collision-detection`
- `docs/update-readme`
- `refactor/physics-system`

### Commit Messages

Follow conventional commits:
```
type(scope): description

[optional body]

[optional footer]
```

Types:
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation
- `style`: Formatting
- `refactor`: Code refactoring
- `test`: Adding tests
- `chore`: Maintenance

Examples:
```
feat(physics): add capsule collider support
fix(render): resolve WebGL context loss issue
docs(readme): update installation instructions
```

## Testing

### Running Tests

```bash
# Run all Rust tests
cargo test

# Run specific crate tests
cargo test -p boxengine-physics

# Run with output
cargo test -- --nocapture

# Run JavaScript tests
cd js && npm test
```

### Writing Tests

- Add unit tests for new functionality
- Add integration tests for complex features
- Ensure all tests pass before submitting

Example test:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_new_feature() {
        let result = my_function();
        assert_eq!(result, expected_value);
    }
}
```

## Submitting Changes

### Pull Request Process

1. Update documentation if needed
2. Add tests for new functionality
3. Ensure all tests pass
4. Update CHANGELOG.md
5. Submit PR with clear description

### PR Description

Include:
- What changes were made
- Why changes were made
- How to test changes
- Related issues

## Style Guidelines

### Rust

- Follow Rust style guide
- Use `cargo fmt` for formatting
- Use `cargo clippy` for linting
- Add documentation comments for public APIs

### TypeScript

- Use ESLint for linting
- Use Prettier for formatting
- Add JSDoc comments for public APIs

### Documentation

- Use clear, concise language
- Include code examples
- Keep documentation up to date

## Community

- Join our [Discord](https://discord.gg/boxuniverse)
- Follow us on [Twitter](https://twitter.com/boxuniverse)
- Read our [Blog](https://blog.boxuniverse.dev)

## Questions?

Feel free to ask questions by:
- Opening an issue
- Joining our Discord
- Emailing us at dev@boxuniverse.dev

Thank you for contributing!
