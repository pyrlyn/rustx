# Pipe operator (`|>`)

`|>` passes the expression on its left into the function, call, or closure on its right, letting free-function pipelines and wrappers read left-to-right. Problem: [23, Pipe operator for left-to-right pipelines](../../problems/23-pipe-operator.md).

```rust
rustx::sugar! {
    fn double(n: i32) -> i32 { n * 2 }
    fn clamp(lo: i32, val: i32, hi: i32) -> i32 { val.clamp(lo, hi) }
    fn parse_i32(s: &str) -> Result<i32, std::num::ParseIntError> { s.trim().parse() }

    fn process(raw: &str) -> Result<i32, std::num::ParseIntError> {
        raw |> parse_i32? |> double |> clamp(0, _, 10) |> Ok
    }
}

assert_eq!(process(" 4 "), Ok(8));
assert_eq!(process(" 9 "), Ok(10));
```

Becomes:

```rust
fn double(n: i32) -> i32 { n * 2 }
fn clamp(lo: i32, val: i32, hi: i32) -> i32 { val.clamp(lo, hi) }
fn parse_i32(s: &str) -> Result<i32, std::num::ParseIntError> { s.trim().parse() }

fn process(raw: &str) -> Result<i32, std::num::ParseIntError> {
    Ok(clamp(0, double(parse_i32(raw)?), 10))
}
```

When a call stage has no top-level `_` placeholder (`x |> f(a)`), the piped value becomes the first argument (`f(x, a)`). With one top-level `_` (`x |> f(a, _)`), it replaces `_` (`f(a, x)`). Closures (`x |> |v| v + 1`), parenthesized callables (`x |> (make_fn())`), and trailing `?` / `.await` suffixes are all supported.

## Limits

- Only inside `sugar!` and `.rustx` files: `|>` is not valid Rust syntax.
- A single call stage may use `_` at most once so the piped value is always evaluated once.
- `macro_rules!` definition bodies are skipped so custom macro DSLs using `|>` are not rewritten.
