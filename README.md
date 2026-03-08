# converge-experience

Experience store implementations for the [Converge](https://converge.zone) platform.

## Overview

Concrete implementations of the `ExperienceStore` trait from `converge-core`:

- **`InMemoryExperienceStore`** — in-memory store for dev and testing
- **`SurrealDbExperienceStore`** — SurrealDB-backed store (feature-gated)

## Usage

```toml
[dependencies]
converge-experience = "0.1.0"

# For SurrealDB backend:
converge-experience = { version = "0.1.0", features = ["surrealdb"] }
```

## License

MIT — Copyright 2024-2025 Aprio One AB, Sweden
