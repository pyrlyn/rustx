# String interpolation (`$"..."`)

`$"..."` interpolates arbitrary Rust expressions and format specifiers directly into a `String`, expanding to `::std::format!`. Problem: [22, String interpolation with expressions](../../problems/22-string-interpolation.md).

```rust
rustx::sugar! {
    struct Item {
        name: String,
        price_cents: u32,
    }

    fn describe(item: &Item, qty: u32) -> String {
        $"x{qty} {item.name}: ${item.price_cents * qty / 100}.{item.price_cents * qty % 100:02}"
    }
}

let item = Item { name: String::from("tea"), price_cents: 250 };
assert_eq!(describe(&item, 3), "x3 tea: $7.50");
```

Becomes:

```rust
struct Item {
    name: String,
    price_cents: u32,
}

fn describe(item: &Item, qty: u32) -> String {
    ::std::format!(
        "x{} {}: ${}.{:02}",
        qty,
        item.name,
        item.price_cents * qty / 100,
        item.price_cents * qty % 100,
    )
}
```

Use `{{` and `}}` for literal braces. Raw string literals (`$r"..."`, `$r#"..."#`) work the same way. Because string interpolation runs before expression sugar passes, sugar such as `.parse<u32>()` or `|>` works inside `{..}`.

## Limits

- Only inside `sugar!` and `.rustx` files: `$` before a string literal is not valid Rust syntax.
- Each `{..}` hole must hold a single expression; an unclosed `{`, unmatched `}`, or empty `{}` is an error.
- Only plain and raw string literals (`$"..."`, `$r"..."`) are interpolated; byte and C strings are untouched.
