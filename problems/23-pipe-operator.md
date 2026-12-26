# Pipe operator for left-to-right pipelines

## As is (Rust)

```rust
let config = Arc::new(validate(parse(load_raw(path)?)?, &defaults)?);
```

## Desired (sugar)

```rust
let config = path |> load_raw? |> parse? |> validate(_, &defaults)? |> Arc::new;
```

## Implementation

Token pass (`passes/pipe.rs`) in `sugar!` and `.rustx` files. `|>` (a joint `|` followed immediately by `>`) is never valid Rust, and `macro_rules!` definition bodies are skipped so custom macro DSLs stay untouched.

`lhs |> rhs` is left-associative with low precedence (lower than binary operators, higher than assignment, `,`, `;`, `=>`, and statement keywords):

- `x |> f` → `f(x)` (paths, associated functions, enum constructors, turbofish paths).
- `x |> f(a, b)` → `f(x, a, b)` (prepends `x` as the first argument when no top-level `_` placeholder appears).
- `x |> f(a, _, b)` → `f(a, x, b)` (substitutes a single top-level `_` placeholder; more than one `_` is an error).
- `x |> |v| v + 1` and `x |> (expr)` → `(|v| v + 1)(x)` and `(expr)(x)`.
- Trailing `?` and `.await` attach outside the rewritten call (`x |> fetch(&c).await? |> parse?` → `parse(fetch(x, &c).await?)?`).

## Detailed example

### As is (valid Rust)

```rust
use std::sync::Arc;

fn parse_port(raw: &str) -> Result<u16, std::num::ParseIntError> {
    raw.trim().parse()
}

fn clamp_port(min: u16, port: u16, max: u16) -> u16 {
    port.clamp(min, max)
}

pub fn resolve_port(raw: &str) -> Result<Arc<u16>, std::num::ParseIntError> {
    Ok(Arc::new(clamp_port(1024, parse_port(raw)?, 65535)))
}
```

### Desired (Rustx)

```rust
use std::sync::Arc;

fn parse_port(raw: &str) -> Result<u16, std::num::ParseIntError> {
    raw.trim().parse()
}

fn clamp_port(min: u16, port: u16, max: u16) -> u16 {
    port.clamp(min, max)
}

pub fn resolve_port(raw: &str) -> Result<Arc<u16>, std::num::ParseIntError> {
    raw |> parse_port? |> clamp_port(1024, _, 65535) |> Arc::new |> Ok
}
```

### What changed

- Free-function chains, wrapper constructors (`Some`, `Ok`, `Box::new`, `Arc::new`), and `?` / `.await` steps read top-to-bottom / left-to-right instead of inside-out or split across temporary `let` bindings.
- No extension traits are required to chain functions from other modules or crates.
