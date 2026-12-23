# String interpolation with expressions

## As is (Rust)

```rust
let msg = format!(
    "user {} ({}) spent {:.2} across {} items",
    user.name,
    user.id,
    order.total * tax,
    order.items.len(),
);
```

## Desired (sugar)

```rust
let msg = $"user {user.name} ({user.id}) spent {order.total * tax:.2} across {order.items.len()} items";
```

## Implementation

Token pass (`passes/string_interp.rs`) in `sugar!` and `.rustx` files. `$` followed by a string literal is never valid Rust (even in `macro_rules!`, `$` only introduces identifiers, `crate`, or repetition groups), so valid Rust passes through unchanged.

Each `{expr}` or `{expr:spec}` hole splits on the top-level single `:` (ignoring `::`, nested groups, strings, and character literals), moves `expr` into a positional argument of `::std::format!`, and keeps `{}` or `{:spec}` in the format string. `{{` and `}}` remain escaped braces. Because the pass runs early in `TOKEN_PASSES`, expression sugar inside `{..}` (such as `.parse<u32>()` or `|>`) is lowered by later passes.

## Detailed example

### As is (valid Rust)

```rust
struct Order {
    id: u64,
    customer: String,
    cents: u64,
    items: Vec<String>,
}

pub fn summary(order: &Order) -> String {
    format!(
        "#{:04} {} — ${:.2} ({} items, first: {:?})",
        order.id,
        order.customer,
        order.cents as f64 / 100.0,
        order.items.len(),
        order.items.first(),
    )
}
```

### Desired (Rustx)

```rust
struct Order {
    id: u64,
    customer: String,
    cents: u64,
    items: Vec<String>,
}

pub fn summary(order: &Order) -> String {
    $"#{order.id:04} {order.customer} — ${order.cents as f64 / 100.0:.2} ({order.items.len()} items, first: {order.items.first():?})"
}
```

### What changed

- Rust 1.58 format-argument capture only accepts bare identifiers (`{x}`), not field accesses (`{order.id}`), method calls (`{order.items.len()}`), or arithmetic (`{order.cents as f64 / 100.0}`).
- `$"..."` keeps every expression inline right where it renders while lowering directly to `::std::format!` with zero runtime overhead or dependencies.
