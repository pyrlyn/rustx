<h1><picture><source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg"><img src="assets/logo.svg" width="32" height="32" align="absmiddle" alt=""></picture> Rustx</h1>

## Installation

The steps below are also in [docs/Status.md](docs/Status.md), which the project site uses.

rustx v0.1.0 is not published to crates.io: the names `rustx`, `rustx-core` and `rustx-macros`
are taken there by other projects, and the release has no binary assets. Use the tagged source
from GitHub as a Git dependency:

```toml
[dependencies]
rustx = { git = "https://github.com/pyrlyn/rustx", tag = "v0.1.0" }

# Only for .rustx files desugared by build.rs:
[build-dependencies]
rustx-build = { git = "https://github.com/pyrlyn/rustx", tag = "v0.1.0" }
```

The `rustx-cli` command-line tool (`expand`, `fmt`, `sugar`) is built from the same tag:

```sh
cargo install --git https://github.com/pyrlyn/rustx --tag v0.1.0 rustx-cli
```

### Agent skill

[skills/rustx-migrate](skills/rustx-migrate/SKILL.md) tells a coding agent how to move a crate from plain Rust to rustx and how to check the result. It is in the open Agent Skills format, so copy the directory to where your agent looks for skills, for example `.claude/skills/` of your project for Claude Code:

```sh
git clone --depth 1 https://github.com/pyrlyn/rustx
mkdir -p .claude/skills
cp -r rustx/skills/rustx-migrate .claude/skills/
```

See the [user guide](docs/guide/README.md).

Rustx is a syntax layer over Rust. It stays as close to Rust as possible and only simplifies the places people find hardest to read and write. Everything desugars into ordinary Rust through procedural macros built on `syn`; there is no custom compiler. There are two entry points: `sugar! { .. }` for the full vocabulary and attribute macros (`#[data]`, `#[display]`, `#[delegate]`, `#[newtype]`, `#[variants]`, `#[sugared]`) for code that is already valid Rust.

Status: early implementation. M0–M9 are in: every item of the catalog below works in `sugar!`, the attribute-shaped ones also as attribute macros and under `#[sugared]`; `.rustx` files desugar through `build.rs`; `rustx-cli` expands, formats (`fmt`) and converts plain Rust back into sugar (`sugar`: `var`, method generics, `rc`/`weak`, `~Trait`, `iter`, string literals, `into`, `throws`, parameter and field defaults, inline bounds). Valid Rust passes through unchanged. See the [user guide](docs/guide/README.md); later work is in [roadmap.md](roadmap.md).

- [SPEC.md](SPEC.md): the syntax, expansion, errors and limits of each sugar item, and what the conversion from plain Rust guarantees.
- [ARCHITECTURE.md](ARCHITECTURE.md): how it is built.
- [research.md](research.md): why these items were chosen, with sources, and what upstream Rust already fixes.

## Performance

In a recorded local debug-build benchmark of reverse sugar, selection among
20,000 disjoint edits took **10.663 ms**, down from **4.899 s** with the
previous pairwise conflict check (about **459× faster** in that case).
This measures edit selection only, not end-to-end CLI throughput or release
performance. See the [measurement notes](done.md) for context.

## Usage

```rust
rustx::sugar! {
    fn total(xs: &[u32]) -> u32 { var sum = 0; for x in xs { sum += x; } sum }
}

#[rustx::data(builder)]
pub struct User { name: String, #[default(18)] age: u8 }

#[rustx::display]
#[derive(Debug)]
pub enum LoadError {
    #[display("io error: {0}")]
    Io(#[from] std::io::Error),
}
```

`sugar! { .. }` takes the full vocabulary; the attribute macros run one sugar item on valid Rust, and `#[sugared]` runs all of them across a module. Whole files of sugar can be `.rustx` files desugared by `build.rs` through `rustx-build`. `rustx-cli` shows the plain Rust (`expand`), moves plain Rust onto sugar (`sugar`) and formats `.rustx` files and `sugar!` bodies (`fmt`).

## Guide

The [user guide](docs/guide/README.md) has a page per entry point and per sugar item, each with the plain Rust it becomes and its limits. Its examples are compiled as doc tests of the `rustx` crate.

- Entry points: [`sugar!`](docs/guide/sugar-macro.md), [attribute macros](docs/guide/attribute-macros.md), [`#[sugared]`](docs/guide/sugared.md), [`build.rs`](docs/guide/build-rs.md), [`rustx-cli expand` and `sugar`](docs/guide/cli.md), [`rustx-cli fmt`](docs/guide/fmt.md), [the `dyn` feature](docs/guide/dyn-feature.md).
- Sugar items: the [index](docs/guide/README.md#sugar-items), in the order of the catalog below.
- Cases: [ordinary Rust beside the same behavior in rustx](docs/cases/README.md).

## Catalog

Each file shows the problem in short form, then a detailed example in valid Rust and the same code with sugar.

| # | Problem | Sugar |
| --- | --- | --- |
| 1 | [Lifetimes in return types](problems/01-return-lifetimes.md) | `-> &from(xs) Item` |
| 2 | [Ubiquitous `mut`](problems/02-ubiquitous-mut.md) | `var x = ..` |
| 3 | [Long signatures with generics and `where`](problems/03-long-signatures.md) | `x: T: Clone + Debug` |
| 4 | [`dyn Trait` in signatures](problems/04-dyn-trait.md) | `~Trait` |
| 5 | [Manual `impl` for simple cases](problems/05-manual-impl.md) | `Io(from io::Error)` |
| 6 | [Turbofish](problems/06-turbofish.md) | `.parse<u32>()`, `.collect<Vec>()` |
| 7 | [Trait boilerplate: delegation](problems/07-trait-delegation.md) | `#[delegate(Read)]` |
| 8 | [Constructors and getters](problems/08-constructors-getters.md) | `#[data]` |
| 9 | [`impl Trait` and complex iterator returns](problems/09-impl-iterator.md) | `-> iter &T` |
| 10 | [Errors and `Result`](problems/10-errors-result.md) | `-> T throws`, `throw e` |
| 11 | [Cloning for closures](problems/11-closure-clones.md) | `move[a.clone()] \|\| ..` |
| 12 | [`Arc<Mutex<T>>` and lock noise](problems/12-arc-mutex.md) | `shared x = ..` |
| 13 | [Explicit `as` and `into()`](problems/13-as-into.md) | implicit lossless `into()` |
| 14 | [`async` with `Pin` and `Box` in traits](problems/14-async-traits.md) | plain `async fn`, boxed for `dyn` |
| 15 | [`String` vs `&str` at API boundaries](problems/15-string-params.md) | `name: into String`, `"lit"` into `String` fields |
| 16 | [`Rc<RefCell<T>>` in trees and graphs](problems/16-rc-refcell.md) | `rc T`, `weak T` |
| 17 | [Default values](problems/17-default-values.md) | `port: u16 = 8080`, `S { a: 1, .. }` |
| 18 | [Walls of `#[derive(..)]`](problems/18-derive-walls.md) | `derive Id = Debug, Clone, ..;` |
| 19 | [Lifetime parameters spreading through structs](problems/19-struct-lifetimes.md) | `#[borrows] struct Lexer { src: &str }` |
| 20 | [Newtype boilerplate](problems/20-newtypes.md) | `#[newtype(deref, display, from_str)]` |
| 21 | [Repeated bound sets](problems/21-bound-aliases.md) | `bound Key = Clone + Eq + Hash;` |
| 22 | [String interpolation with expressions](problems/22-string-interpolation.md) | `$"hello {user.name}, total = {a + b:.2}"` |
| 23 | [Pipe operator for left-to-right pipelines](problems/23-pipe-operator.md) | `raw \|> parse? \|> validate(_, &cfg)?` |
| 24 | [Enum variant predicates and extractors](problems/24-enum-variants.md) | `#[variants(as_mut, into)]` |

## Related projects

- [ZRust](https://github.com/pyrlyn/zrust): An experimental Zig code generator for Rust that reuses the `rustc` frontend.
- [Cargo Slim](https://github.com/pyrlyn/cargo-slim): A patched Cargo with content-hash fingerprints and a hard-linked store for build artifacts.

## License

GNU General Public License v3.0 or later (`GPL-3.0-or-later`). See [LICENSE](LICENSE).
