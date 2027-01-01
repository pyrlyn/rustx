---
name: rustx-migrate
description: Move a Rust crate, or one of its files, from plain Rust to rustx sugar with rustx-cli, and prove that it still behaves the same. Use when asked to convert, migrate or port Rust code to rustx, or to add rustx to an existing crate.
---

# Move plain Rust to rustx

rustx is a syntax layer over Rust that desugars into ordinary Rust. `rustx-cli sugar` rewrites only code that the sugar expands back to exactly, so a converted file means the same as before. Your job is to wire the result in, check it, and add by hand only what the tool leaves.

Move one file at a time. Below the file is `src/stats.rs`; use your own path in every step.

## 1. Before you start

You need `rustx-cli`, and a commit where the crate's tests pass:

```sh
rustx-cli --help
cargo test
```

If `rustx-cli` is missing, install it from its tag:

```text
cargo install --git https://github.com/pyrlyn/rustx --tag v0.1.0 rustx-cli
```

If a test fails before the move, stop and say so: you could not tell later what the move broke.

## 2. Convert the file

```sh
rustx-cli sugar src/stats.rs > src/stats.rustx
diff src/stats.rs src/stats.rustx
```

- No difference: nothing in the file has a short form. Delete the `.rustx` file and take another one.
- An error with `file:line:column`: the file has code that rustx would read as sugar already, such as `var x` inside a macro call. Leave the file as it is and report it.

Then read the Rust that the new file stands for. It has full std paths and no comments; otherwise it must be the code you started from:

```sh
rustx-cli expand src/stats.rustx
```

## 3. Wire it in

Add the crates to `Cargo.toml`, both from the same tag:

```toml
[dependencies]
rustx = { git = "https://github.com/pyrlyn/rustx", tag = "v0.1.0" }

[build-dependencies]
rustx-build = { git = "https://github.com/pyrlyn/rustx", tag = "v0.1.0" }
```

Desugar every `.rustx` file below `src` in `build.rs`. If the crate has a build script already, add the `if let` to its `main`:

```rust
fn main() {
    if let Err(err) = rustx_build::expand_dir("src") {
        err.emit();
    }
}
```

Replace the whole content of `src/stats.rs` with one line, whose path is that of the file with the extension `.rs`. The module tree stays as it was:

```rust
include!(concat!(env!("OUT_DIR"), "/src/stats.rs"));
```

`include!` rejects inner attributes. Move `//!` docs and `#![..]` lines from the top of `src/stats.rustx` to the top of `src/stats.rs`, above the `include!`.

For a few items in a file that otherwise stays plain, paste their sugar into `rustx::sugar! { .. }` in the `.rs` file instead. That needs no build script and no `rustx-build`.

## 4. Check the move

```sh
cargo check --all-targets
cargo test
```

An error in a `.rustx` file names its line and column. For an error in the generated file, compare with `rustx-cli expand`. Never change or skip a test to make the move pass: if behaviour differs, put the old file back with `git` and report it.

Commit this step alone, so that the review can see that nothing was written by hand.

## 5. Add sugar by hand

The tool stops where the expansion would differ from your code, even when the meaning is the same. These forms are worth changing by hand, each followed by step 4:

| Plain Rust | Sugar | Page |
| --- | --- | --- |
| `x.into()` on an `impl Into<T>` parameter | `name: into T` | [into-params.md](https://github.com/pyrlyn/rustx/blob/main/docs/guide/into-params.md) |
| `"..".to_string()` where a `String` is expected | `".."` | [string-literals.md](https://github.com/pyrlyn/rustx/blob/main/docs/guide/string-literals.md) |
| A hand-written constructor and getters | `#[data]` | [data.md](https://github.com/pyrlyn/rustx/blob/main/docs/guide/data.md) |
| Hand-written `From` and `Display` of an error enum | `from` and `#[display]` | [from-display.md](https://github.com/pyrlyn/rustx/blob/main/docs/guide/from-display.md) |
| `return Err(e.into())` | `throw e` in a `throws` fn | [throws.md](https://github.com/pyrlyn/rustx/blob/main/docs/guide/throws.md) |
| `format!("{} items", list.len())` | `$"{list.len()} items"` | [string-interpolation.md](https://github.com/pyrlyn/rustx/blob/main/docs/guide/string-interpolation.md) |

<<<<<<< HEAD
Read the page before you use an item: it shows the plain Rust the item becomes, and its limits. [SPEC.md](https://github.com/pyrlyn/rustx/blob/main/SPEC.md) has the exact syntax and every error. Do not use sugar that is not in it. [Moving a crate](https://github.com/pyrlyn/rustx/blob/main/docs/guide/migrate.md) lists everything the tool converts and what it never does.
=======
Read the page before you use an item: it shows the plain Rust the item becomes, and its limits. Do not use sugar that is not in the [guide](https://github.com/pyrlyn/rustx/blob/main/docs/guide/README.md). [Moving a crate](https://github.com/pyrlyn/rustx/blob/main/docs/guide/migrate.md) lists everything the tool converts and what it never does.
>>>>>>> refs/mg/base

Two limits matter most for a move:

- `sugar!` and a `.rustx` file see only themselves. Parameter defaults change the calls in the same file; a call in another file still passes an `Option`.
- rustfmt does not format sugar. Run `rustx-cli fmt` on the files instead.

## 6. Report

Say which files moved, which stayed and why, what you wrote by hand, and that the tests pass.
