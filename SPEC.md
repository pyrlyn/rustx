# Rustx specification

What each sugar item accepts, what it expands to, which errors it reports, and what `rustx-cli sugar` guarantees. This page is normative: when the code and this page differ, one of them has a bug.

The [user guide](docs/guide/README.md) teaches the same items with longer examples, the files in [problems/](problems) say why each one exists, and [ARCHITECTURE.md](ARCHITECTURE.md) says how the expansion is built. `crates/rustx-core/tests/spec.rs` checks this page: every pass and every reverse rule has a section, every example expands to the code below it, and every error the test suite pins is listed.

## Terms and notation

- **Input**: the tokens of one `sugar! { .. }` call, one `.rustx` file, or the item under one attribute macro. An item of the sugar sees its input and nothing else.
- **Syntax** blocks use `?` for optional, `*` for repeated, `|` for a choice and quotes for literal tokens. `IDENT`, `LITERAL`, `Type`, `Expr`, `Pattern`, `Path`, `Visibility`, `OuterAttribute`, `Block`, `GenericArgs` and `TypeParamBounds` are those of the [Rust reference](https://doc.rust-lang.org/reference/), and sugar may appear inside them.
- **Errors** blocks hold one message a line. `…` stands for a name or a piece of code from the input. An error points at the token of the sugar that caused it.
- In the examples, the first block is sugar and the second is its expansion, formatted.

## Entry points

| Entry point | Input | Passes |
| --- | --- | --- |
| [`sugar! { .. }`](docs/guide/sugar-macro.md) | Any tokens with balanced delimiters | All |
| [`.rustx` file through `build.rs`](docs/guide/build-rs.md), [`rustx-cli expand`](docs/guide/cli.md) | The text of the file | All |
| [`#[sugared]`](docs/guide/sugared.md) | One item that is valid Rust, a module included | The AST passes |
| [`#[data]`, `#[display]`, `#[delegate]`, `#[newtype]`, `#[variants]`](docs/guide/attribute-macros.md) | One item that is valid Rust | The pass of that item |

An attribute macro gets its item after rustc has parsed it, so only sugar that is valid Rust works there: `#[data]`, `#[display]` with `#[from]`, `#[delegate]`, `#[newtype]`, `#[variants]`, `#[borrows]`, `#[widen]` and string literals into `String`.

The entry points report these errors of their own:

```text errors
`#[sugared]` takes no arguments
`#[data]` needs a struct with named fields
`#[newtype]` needs a tuple struct with one field
`#[variants]` goes on an enum
`#[display]` needs an enum whose variants carry `#[display("..")]`; for `#[from]` alone, use `#[sugared]`
`#[delegate]` needs a struct with `#[delegate(Trait)]` on a field
`#[delegate]` on a struct knows only the built-in std traits; list the methods to forward, as in `Shape { fn area(&self) -> f64; }`, or put `#[sugared]` on a module that declares the trait
`#[delegate]` on a struct cannot see the hand-written impl `except(..)` adds to; put `#[sugared]` on a module that holds both
`#[newtype]` on a struct cannot see the `validate` function next to it; put `#[sugared]` on a module that declares both
```

The attributes that take flags (`#[data]`, `#[newtype]`, `#[variants]`) share these:

```text errors
`#[…]` takes flags in parentheses: `…`
this `#[…]` flag is given twice
the `#[…]` flag `…` takes no value
```

## Expansion contract

1. **Valid Rust passes through.** Code without sugar expands to the same tokens. There are two exceptions: in a comma-separated list, `(a.b < c, d > (e))` is read as the call `a.b::<c, d>(e)`, and a macro call whose arguments hold tokens that read as sugar, such as `var x`, receives the expansion. Parentheses around the comparison keep the first as written.
2. **Names stay names.** `var`, `shared`, `bound`, `derive`, `from`, `into`, `iter`, `rc`, `weak`, `throw` and `throws` are sugar only where the sections below say so, which is where the same tokens are not valid Rust. Elsewhere, and as `r#name`, they are ordinary identifiers.
3. **Order.** Passes that rewrite tokens run first, because their result must parse as Rust. Then the passes on the parsed file run. Several items may be used in one piece of code.
4. **Errors.** A failed token pass ends the expansion with every error it found. The passes on the parsed file all run, and their errors are reported together. `sugar!` turns each into a `compile_error!`; `rustx-cli` prints `file:line:column: message`.
5. **Full paths.** Expansions name std items by full path (`::core::option::Option`), so imports of the input neither break nor change them.
6. **Reserved names.** Generated names start with `__rustx_` or `__Rustx`. The input must not use them.
7. **No types.** A macro sees tokens. Where an item needs a type, it uses only types written in the input, and matches structs and fns by name.

## Sugar items

### `var` bindings

Passes: `var`. Reverse rule: `var`. [Problem](problems/02-ubiquitous-mut.md), [guide](docs/guide/var.md).

**Syntax.** At the start of a statement:

```text
"var" IDENT ( "@" Pattern )? ( ":" Type )? ( "=" Expr ( "else" Block )? )? ";"
```

**Expansion.** `var` becomes `let mut`.

```rustx
fn count() -> u32 {
    var n = 0;
    n += 1;
    n
}
```

```rust
fn count() -> u32 {
    let mut n = 0;
    n += 1;
    n
}
```

**Errors.**

```text errors
`var` takes a single name; to destructure, write `let` and mark each binding (`let (mut a, mut b) = ..`)
`var` already makes the binding mutable; remove `mut`
`var` binds by value; write `let ref mut x` for a mutable reference
`var _` binds no name to mutate; write `let _`
```

**Limits.** A statement starts at the start of a file, block, closure body or match-arm body, after `;`, after a `{ .. }` block and after an attribute. `var (a, b);` stays a call of a function named `var`, and `var [a, b] = ..` stays an index assignment.

### Method generics without turbofish

Passes: `turbofish`. Reverse rule: `turbofish`. [Problem](problems/06-turbofish.md), [guide](docs/guide/turbofish.md).

**Syntax.** In a method call:

```text
Expr "." IDENT "<" GenericArgs ">" "(" ( Expr ( "," Expr )* )? ")"
```

**Expansion.** `::` goes before the `<`. A std collection written without parameters as a whole argument gets `_` for each: `Vec`, `VecDeque`, `LinkedList`, `BinaryHeap`, `HashSet`, `BTreeSet`, `HashMap` and `BTreeMap`.

```rustx
fn numbers(text: &str) -> Vec<u32> {
    text.split(',').map(|part| part.parse<u32>().unwrap()).collect<Vec>()
}
```

```rust
fn numbers(text: &str) -> Vec<u32> {
    text.split(',').map(|part| part.parse::<u32>().unwrap()).collect::<Vec<_>>()
}
```

**Errors.** None of its own. Anything that is not the pattern above is left for the Rust parser.

**Limits.** `Option`, `Result`, `Box`, `Rc` and `Arc` get no `_`. For comparisons in a comma-separated list see rule 1 of the [expansion contract](#expansion-contract).

### Inline bounds

Passes: `inline_bounds`. Reverse rule: `inline_bounds`. [Problem](problems/03-long-signatures.md), [guide](docs/guide/inline-bounds.md).

**Syntax.** In the signature of a fn with a name:

```text
Parameter  = Pattern ":" IDENT ":" TypeParamBounds
ReturnType = "->" a type path with IDENT ":" TypeParamBounds among its generic arguments
```

**Expansion.** The bound moves to the `where` list. Each bounded name is judged in this order:

1. A generic in scope (of the fn, of the enclosing `impl` or `trait`, or `Self`): only the bound is added.
2. A type the input declares or imports, a primitive or a prelude type: an error.
3. Anything else: a new generic parameter, declared once, in order of first appearance.

A struct, enum or union of the input with bounded generics lends its bounds to an `impl` header or a signature that names it with undeclared parameters spelled as in its declaration: `impl Cache<K, V>` becomes `impl<K, V> Cache<K, V> where K: Hash`.

```rustx
fn show(value: T: Clone + Debug) -> Result<T, E: Error> {
    check(value.clone())
}
```

```rust
fn show<T, E>(value: T) -> Result<T, E>
where
    T: Clone + Debug,
    E: Error,
{
    check(value.clone())
}
```

**Errors.**

```text errors
expected bounds after `:`, as in `x: T: Clone`
an inline bound needs a bare generic name such as `T`; bound other types in `where`
`self` takes no inline bound; bound `Self` in `where`
`…` names a type here, not a new generic; bound it in `where`
```

**Limits.** A type from a glob import is unknown, so a new generic shadows it. Closure parameters take no inline bounds, and signatures inside macro bodies are not lowered.

### Boxed trait objects

Passes: `prefix_types`. Reverse rule: `prefix_types`. [Problem](problems/04-dyn-trait.md), [guide](docs/guide/boxed-traits.md).

**Syntax.** In a type:

```text
"~" ( Path | "Fn" "(" Types ")" ( "->" Type )? | "(" TypeParamBounds ")" )
```

**Expansion.** `Box<dyn .. + Send + Sync>`.

```rustx
fn run(job: ~Job, done: ~Fn(u32) -> bool, log: ~(Log + 'static)) {}
```

```rust
fn run(
    job: ::std::boxed::Box<dyn Job + ::core::marker::Send + ::core::marker::Sync>,
    done: ::std::boxed::Box<
        dyn Fn(u32) -> bool + ::core::marker::Send + ::core::marker::Sync,
    >,
    log: ::std::boxed::Box<
        dyn Log + 'static + ::core::marker::Send + ::core::marker::Sync,
    >,
) {}
```

**Errors.**

```text errors
expected a trait after `~`, as in `~Trait` or `~Fn(T) -> U`
```

**Limits.** A `+` after the trait belongs to the surrounding bounds, as with `&T`: write `~(A + B)`.

### `iter T` returns

Passes: `prefix_types`. Reverse rule: `prefix_types`. [Problem](problems/09-impl-iterator.md), [guide](docs/guide/iter.md).

**Syntax.** In a type position (see [type prefixes](#type-prefixes)):

```text
"iter" Type
```

**Expansion.** `impl Iterator<Item = T> + '_`. With `iter &from(x) T` the lifetime of [`from`](#return-lifetimes) replaces `'_`.

```rustx
impl Topics {
    fn names(&self) -> iter &String {
        self.names.iter()
    }
}
```

```rust
impl Topics {
    fn names(&self) -> impl ::core::iter::Iterator<Item = &String> + '_ {
        self.names.iter()
    }
}
```

**Errors.** None of its own.

**Limits.** The expansion always has `+ '_`, which needs an elided lifetime in the signature.

### `rc` and `weak`

Passes: `prefix_types`, `rc_values`, `rc_borrows`. Reverse rules: `prefix_types`, `rc_values`. [Problem](problems/16-rc-refcell.md), [guide](docs/guide/rc.md).

**Syntax.** In a type position (see [type prefixes](#type-prefixes)), and where an expression starts:

```text
Type = ( "rc" | "weak" ) Type
Expr = "rc" Expr
```

**Expansion.**

- `rc T` is `Rc<RefCell<T>>` and `weak T` is `Weak<RefCell<T>>`.
- `rc e` is `Rc::new(RefCell::new(e))`. The value runs to the next `,` or `;` or to the end of its group, like the operand of `return`.
- On a binding whose type is written `rc T` or `&rc T`, or that a `let` binds to `rc e`, a field access or a method call on the value goes through `borrow_mut()` when it writes and `borrow()` otherwise. It writes when it assigns, takes `&mut`, or calls a known `&mut self` method of std.
- A statement, block tail or `if` / `while` condition with one access borrows for it. One with more takes one guard for all of them, mutable if any of them writes.
- `borrow`, `borrow_mut`, `try_borrow`, `try_borrow_mut`, `with`, `with_mut` and `clone` are methods of the handle and stay as written.

```rustx
struct Node {
    size: u32,
    parent: Option<weak Node>,
}

fn grow() -> rc Node {
    let node = rc Node { size: 1, parent: None };
    node.size = 2;
    node.size += node.size;
    node
}
```

```rust
struct Node {
    size: u32,
    parent: Option<::std::rc::Weak<::core::cell::RefCell<Node>>>,
}
fn grow() -> ::std::rc::Rc<::core::cell::RefCell<Node>> {
    let node = ::std::rc::Rc::new(
        ::std::cell::RefCell::new(Node { size: 1, parent: None }),
    );
    node.borrow_mut().size = 2;
    {
        let __rustx_node = &mut *node.borrow_mut();
        __rustx_node.size += __rustx_node.size;
    };
    node
}
```

**Errors.**

```text errors
expected an expression after `rc`, as in `rc value`; a type here needs the plain `Rc<RefCell<T>>` spelling
```

**Limits.**

- A value that starts with an operator or a delimiter (`rc &x`, `rc -1`, `rc (x)`) is valid Rust with a name `rc`, so it stays.
- In a struct literal, a bare name after `rc` reads as a type: write `S { f: (rc x) }`.
- Tracked are `let` bindings and the parameters of fns and closures. Fields typed `rc T`, bindings without a written type and bindings made inside a macro call keep explicit borrows.
- A `&mut self` method of a user type gets `borrow()` and does not compile; call it in `with_mut(|v| ..)` of `rustx::RcExt`.
- `RefCell` still panics at run time on conflicting borrows.
- With `std::borrow::Borrow` or `BorrowMut` imported, the generated calls resolve to those traits, as hand-written ones do.

### `shared` bindings

Passes: `shared`, `prefix_types`. Reverse rule: none. [Problem](problems/12-arc-mutex.md), [guide](docs/guide/shared.md).

**Syntax.** At the start of a statement, and in a type position (see [type prefixes](#type-prefixes)):

```text
Statement = "shared" IDENT ( ":" Type )? "=" Expr ";"
Type      = "shared" Type
```

**Expansion.**

- `shared T` is `rustx::Shared<T>`.
- `shared s = e;` is `let s = Shared::new(e);`, and a field access or a method call on the value goes through `s.lock()`. Accesses are grouped into guards as for [`rc`](#rc-and-weak).
- When the scope only reads the value and never uses the handle, the binding is `Arc::new(e)` without a lock.
- `lock`, `with`, `with_mut`, `is_poisoned` and `clone` are methods of the handle and stay as written.

```rustx
fn run() -> u32 {
    shared hits = Hits { all: 0 };
    hits.all += 1;
    hits.all
}
```

```rust
fn run() -> u32 {
    let hits = ::rustx::Shared::new(Hits { all: 0 });
    hits.lock().all += 1;
    hits.lock().all
}
```

**Errors.**

```text errors
`shared` takes a single name, as in `shared name = value;`
`shared` needs a value, as in `shared name = value;`
a `shared` value changes through its lock, so the binding needs no `mut`; remove it
a `shared` binding cannot be declared inside a macro call; declare it before the call
```

**Limits.**

- Nothing is atomic across statements: use `with` or `with_mut`.
- A `&mut self` method of a user type does not count as a write, so a binding that is otherwise only read becomes an `Arc`, and the call does not compile. Write `s.lock().m()`.
- Parameters and fields typed `shared T`, and clones bound to another name, call `lock()` by hand.
- Macro bodies that are not lists of expressions are not rewritten.

### Return lifetimes

Passes: `from_lifetimes`. Reverse rule: none. [Problem](problems/01-return-lifetimes.md), [guide](docs/guide/from-lifetimes.md).

**Syntax.** In the return type of a fn:

```text
"&" "mut"? "from" "(" IDENT ( "," IDENT )* ")" Type
```

**Expansion.** The fn gets a lifetime, used by the returned reference and by the outer reference of each named parameter. Parameters named together share one lifetime. `&from(Self) T` and `&from(Type) T` name the lifetime of a [`#[borrows]`](#borrows-types) type.

```rustx
fn longest(a: &str, b: &str, sep: &str) -> &from(a, b) str {
    if a.len() >= b.len() { a } else { b }
}
```

```rust
fn longest<'__rustx_from_a>(
    a: &'__rustx_from_a str,
    b: &'__rustx_from_a str,
    sep: &str,
) -> &'__rustx_from_a str {
    if a.len() >= b.len() { a } else { b }
}
```

**Errors.**

```text errors
expected parameter names in `from(..)`, as in `&from(xs) T` or `&from(a, b) T`
`&from(..)` only works in the return type of a function
`from(..)` names `…`, which is not a parameter here
`…` is not a reference, so `from(..)` cannot borrow from it
`'_` would borrow from several `from(..)` sources here; name them in one `from(a, b)`
`from(…)` names a type's lifetime, so it takes no other names
`from(Self)` only works in an `impl` of a `#[borrows]` type
`from(…)` borrows from a `…` parameter, but no parameter here has type `…` without a lifetime
```

**Limits.** A parameter that is destructured cannot be named. In `&Vec<&str>` the inner `&str` keeps its own lifetime. `&from(x)` followed by something that starts no type is a borrow of a call to a fn named `from`.

### `#[borrows]` types

Passes: `borrows`. Reverse rule: none. [Problem](problems/19-struct-lifetimes.md), [guide](docs/guide/borrows.md).

**Syntax.**

```text
"#[borrows]" on a struct or an enum
```

**Expansion.** The type gets one lifetime: first in its generics, on every reference without a lifetime and every `'_` in its fields, and on every `#[borrows]` type named there. An `impl` whose header names the type without a lifetime gets it too, and so do the `#[borrows]` types in the signatures inside. Elided references in signatures stay elided.

```rustx
#[borrows]
struct Lexer {
    src: &str,
}

impl Lexer {
    fn rest(&self) -> &from(Self) str {
        self.src
    }
}
```

```rust
struct Lexer<'__rustx_borrows> {
    src: &'__rustx_borrows str,
}
impl<'__rustx_borrows> Lexer<'__rustx_borrows> {
    fn rest(&self) -> &'__rustx_borrows str {
        self.src
    }
}
```

**Errors.**

```text errors
`#[borrows]` takes no arguments
`#[borrows]` is given twice
`#[borrows]` adds exactly one lifetime, and `…` already declares `…`; a type with several lifetimes keeps explicit parameters
`…` holds no reference without a lifetime, so `#[borrows]` has nothing to add
```

**Limits.** Types are matched by their last path segment across the whole input, ignoring modules. Fn bodies are not rewritten. `fn(&T)` keeps its own elision. Under `#[sugared]` only an `impl` inside the same item gets the lifetime.

### `into T` parameters

Passes: `into_params`. Reverse rule: `into_params`. [Problem](problems/15-string-params.md), [guide](docs/guide/into-params.md).

**Syntax.** In the parameter list of a fn with a name:

```text
( "mut" | "ref" )? IDENT ":" "into" Type
```

**Expansion.** The type becomes `impl Into<T>`, and the body starts with the conversion. A declaration without a body gets only the type.

```rustx
fn tag(name: into String) -> Tag {
    Tag(name)
}
```

```rust
fn tag(name: impl ::core::convert::Into<String>) -> Tag {
    let name: String = ::core::convert::Into::into(name);
    Tag(name)
}
```

**Errors.**

```text errors
expected a type after `into`, as in `name: into String`
`into` needs a plain parameter name such as `name`, not a pattern
`self` cannot take `into`; convert it in the body
```

**Limits.** A type that starts with `<` or `::` needs parentheses: `x: into (<T as Tr>::A)`. In an `async fn` the conversion runs when the future is first polled.

### String literals into `String`

Passes: `string_literals`. Reverse rule: `string_literals`. [Problem](problems/15-string-params.md), [guide](docs/guide/string-literals.md).

**Syntax.** A string literal, raw or not, in a fn body where the input writes `String`. `Some(literal)` counts for `Option<String>`, and the literals of `vec![..]` for `Vec<String>`.

**Expansion.** The literal becomes `String::from(literal)`. These places count: a `let` with a type, an assignment to a local or a field, an argument of a fn of the input called by path, and a field in a literal of a struct of the input.

```rustx
struct Contact {
    name: String,
    tags: Vec<String>,
}

fn ann() -> Contact {
    Contact { name: "Ann", tags: vec!["work"] }
}
```

```rust
struct Contact {
    name: String,
    tags: Vec<String>,
}
fn ann() -> Contact {
    Contact {
        name: ::std::string::String::from("Ann"),
        tags: vec![::std::string::String::from("work")],
    }
}
```

**Errors.** None. A place guessed wrong does not compile, because the conversion names `String`.

**Limits.** Return values, arguments of method calls, the keys of a `HashMap`, `s += "x"`, `const` and `static` items, struct literals inside macro arguments, byte strings and C strings stay as written. `String` is recognised by its written path, so an alias is not.

### `#[widen]` conversions

Passes: `widen`. Reverse rule: none. [Problem](problems/13-as-into.md), [guide](docs/guide/widen.md).

**Syntax.**

```text
"#[widen]" on a fn, an impl or a module
"#![widen]" at the start of the input
```

**Expansion.** In the fn bodies inside, a value whose number type the input writes, going into a place whose number type the input writes, is converted with `From` when std has a lossless conversion between the two. A place is a `let` with a type, a local or a field that is assigned or compound-assigned, or an argument of a fn of the input called by path. A value is a name bound with a written type, a field of a struct of the input reached from one, or `*` of a known reference.

```rustx
#[widen]
fn total(small: u16) -> u32 {
    let wide: u32 = small;
    wide
}
```

```rust
fn total(small: u16) -> u32 {
    let wide: u32 = <::core::primitive::u32 as ::core::convert::From<
        ::core::primitive::u16,
    >>::from(small);
    wide
}
```

**Errors.**

```text errors
`#[widen]` takes no arguments
`#[widen]` is given twice
`#[widen]` goes on a fn, an `impl` or a module, or as `#![widen]` at the start of the input
```

**Limits.** Literals, arithmetic, results of methods, shifts, fields of struct literals, arguments of method calls and lossy pairs (`u64` to `f64`, `usize` to anything) stay as written. Structs and fns are matched by name; a name declared twice with different types is left alone. A wrong guess does not compile, because the conversion names both types. Under `#[sugared]` write `#[widen]` after it.

### `throws` and `throw`

Passes: `throws`, `throw`. Reverse rule: `throws`. [Problem](problems/10-errors-result.md), [guide](docs/guide/throws.md).

**Syntax.** In the return type of a fn with a name, and where an expression starts in its body:

```text
ReturnType = "->" Type "throws" Type?
Expr       = "throw" Expr
```

**Expansion.**

- `-> T throws` is `anyhow::Result<T>`, reached through `rustx`. `-> T throws E` is `Result<T, E>`.
- The tail of the body is wrapped in `Ok(..)` as a whole. A tail that is already a call of `Ok` or `Err`, or that produces no value (`return`, `panic!`, `unreachable!`, `todo!`, `unimplemented!`, a `loop` that no `break` leaves), stays. A body without a tail gets `Ok(())`.
- `throw e` returns `Err(Into::into(e))` under `throws E` and `Err(anyhow!(e))` under plain `throws`, where a string literal is a format string. The value runs to the next `;` or `,` or to the end of its group.

```rustx
fn port(text: &str) -> u16 throws {
    if text.is_empty() {
        throw "empty port";
    }
    text.parse()?
}

fn strict(text: &str) -> u16 throws ParseIntError {
    text.parse()?
}
```

```rust
fn port(text: &str) -> ::rustx::anyhow::Result<u16> {
    if text.is_empty() {
        return ::core::result::Result::Err(::rustx::anyhow::anyhow!("empty port"));
    }
    ::core::result::Result::Ok(text.parse()?)
}
fn strict(text: &str) -> ::core::result::Result<u16, ParseIntError> {
    ::core::result::Result::Ok(text.parse()?)
}
```

**Errors.**

```text errors
`throws` needs a return type before it: `-> T throws`, or `-> () throws` for no value
`throws` is written twice; a return type takes it once
expected an error type after `throws`, as in `-> T throws MyError`
`throw` is only allowed in a fn returning `T throws`
```

**Limits.** A closure, an `async` block, a `const` block and a nested fn have their own return type, so `throw` in them is an error. `throw (e)`, `throw &e` and `throw ::path` read as an identifier `throw`. The arms of an `if` or `match` tail are not entered.

### Parameter defaults and named arguments

Passes: `param_defaults`, `call_defaults`. Reverse rule: `param_defaults`. [Problem](problems/17-default-values.md), [guide](docs/guide/param-defaults.md).

**Syntax.** In the parameter list of a fn with a name and a body, and in the arguments of a call:

```text
Parameter = Pattern ":" Type "=" Expr
Argument  = IDENT ":" Expr
```

**Expansion.**

- The parameter becomes an `Option<T>`, and the body starts by unwrapping it: with `unwrap_or` for a literal, a path, or arithmetic, casts, tuples and arrays of those, and with `unwrap_or_else(|| ..)` for anything else. A default may use the parameters before it.
- In a call of that fn in the same input, an argument given at a defaulted position becomes `Some(..)`, a missing one `None`, and a named one goes to the parameter of that name.
- A path call is matched by its last segment, and by the type before it when there is one. A method call is matched by its name alone.

```rustx
fn connect(host: &str, port: u16 = 5432, user: String = admin()) -> String {
    format!("{user}@{host}:{port}")
}

fn demo() -> [String; 2] {
    [connect("db"), connect("db", user: guest())]
}
```

```rust
fn connect(
    host: &str,
    port: ::core::option::Option<u16>,
    user: ::core::option::Option<String>,
) -> String {
    let port: u16 = port.unwrap_or(5432);
    let user: String = user.unwrap_or_else(|| admin());
    format!("{user}@{host}:{port}")
}
fn demo() -> [String; 2] {
    [
        connect("db", ::core::option::Option::None, ::core::option::Option::None),
        connect(
            "db",
            ::core::option::Option::None,
            ::core::option::Option::Some(guest()),
        ),
    ]
}
```

**Errors.**

```text errors
expected a default value after `=`, as in `port: u16 = 8080`
a `<` in a parameter default must be inside parentheses, as in `ok: bool = (a < b)`
a parameter without a default cannot follow one with a default; move it before the defaulted parameters
a parameter default needs a fn body to apply it; declarations without a body take `Option<T>` instead
`self` takes no default value
expected a value after `…:`
a positional argument cannot follow a named one
a named argument such as `port: 6432` is only allowed in a call
named argument `…` needs a call to a fn with parameter defaults declared in this `sugar!` input
`…` has no parameter named `…`
`…` has no default, so it is passed by position, not by name
`…` is given more than once
too many arguments: `…` takes at most …
missing argument `…` of `…`; only parameters with a default can be left out
`…` matches several fns in this input that read this call differently; calls are matched by name only, so rename one of them
```

**Limits.**

- Calls outside the input see the `Option<T>` signature.
- A defaulted method `len` also rewrites `vec.len()`. `<T as Trait>::f(..)` is not resolved.
- Named arguments are evaluated in declaration order. A call with generic arguments takes none.
- A default that is not constant runs in a closure, so `?`, `return` and `.await` in it act on that closure.

### Field defaults

Passes: `field_defaults`. Reverse rule: `field_defaults`. [Problem](problems/17-default-values.md), [guide](docs/guide/field-defaults.md).

**Syntax.** In a struct with named fields, and at the end of a struct expression:

```text
Field = Visibility? IDENT ":" Type "=" Expr
Rest  = ".."
```

**Expansion.** An `impl Default` follows the struct. A field without a default takes `Default::default()`, and a string literal on a `String` field goes through `Into::into`. A bare `..` in a struct expression becomes `..Default::default()`, also for a struct declared outside the input.

```rustx
struct Config {
    host: String = "127.0.0.1",
    port: u16 = 8080,
    tls: bool,
}

fn public() -> Config {
    Config { port: 443, .. }
}
```

```rust
struct Config {
    host: String,
    port: u16,
    tls: bool,
}
impl ::core::default::Default for Config {
    fn default() -> Self {
        Self {
            host: ::core::convert::Into::into("127.0.0.1"),
            port: 8080,
            tls: ::core::default::Default::default(),
        }
    }
}
fn public() -> Config {
    Config {
        port: 443,
        ..::core::default::Default::default()
    }
}
```

**Errors.**

```text errors
`Default` cannot be derived for a struct with field defaults; remove it from `#[derive(..)]`, the field defaults generate `impl Default`
enum variant fields take no defaults; only struct fields do
union fields take no defaults; only struct fields do
```

A default on a tuple field is an error of the Rust parser.

**Limits.** Inside macro arguments `..` is filled only for std macros that take expressions, such as `vec!` and `assert_eq!`. Bounds are copied, so a generic field without a default needs `T: Default` on the struct.

### `derive` presets

Passes: `derive_presets`. Reverse rule: none. [Problem](problems/18-derive-walls.md), [guide](docs/guide/derive-presets.md).

**Syntax.** Where an item may stand:

```text
"derive" IDENT "=" Path ( "," Path )* ","? ";"
```

**Expansion.** The declaration is removed. In every `#[derive(..)]` of the input, also one level deep in a `#[cfg_attr(..)]`, the name becomes the list, and a derive that is then there twice is kept once. A preset may use other presets.

```rustx
derive Id = Debug, Clone, Copy;

#[derive(Id, PartialEq)]
struct UserId(u64);
```

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
struct UserId(u64);
```

**Errors.**

```text errors
expected `=` after the preset name, as in `derive Id = Debug, Clone;`
expected at least one derive after `=`, as in `derive Id = Debug, Clone;`
expected `;` after the derive list
`derive` presets take no visibility: they exist only inside this `sugar!` input
`derive` presets take no attributes other than docs
`derive` preset `…` is declared twice
`derive` preset `…` shadows the std derive `…`; pick another name
`derive` presets form a cycle: …
```

**Limits.** Presets are one flat set of names for the whole input, modules included. Derives are compared as written, so `Debug` and `std::fmt::Debug` are both kept. Derives inside macro bodies and nested `cfg_attr`s are not expanded.

### `bound` presets

Passes: `bound_presets`. Reverse rule: `bound_presets`. [Problem](problems/21-bound-aliases.md), [guide](docs/guide/bound-presets.md).

**Syntax.** Where an item may stand:

```text
OuterAttribute* Visibility? "bound" IDENT "=" TypeParamBounds ";"
```

**Expansion.** A trait with these supertraits, and an `impl` of it for every type that meets them. Attributes stay on the trait; `#[cfg(..)]` is also copied to the `impl`. The trait is an ordinary one, so other files can use it.

```rustx
pub bound Key = Clone + Eq + Hash;
```

```rust
pub trait Key: Clone + Eq + Hash {}
impl<__RustxSelf: ?::core::marker::Sized + Clone + Eq + Hash> Key for __RustxSelf {}
```

**Errors.**

```text errors
expected `=` after the preset name, as in `bound Name = A + B;`
expected at least one bound after `=`, as in `bound Name = A + B;`
expected `;` after the bound list
`bound` presets take no generic parameters; write a generic trait with a blanket impl instead
```

**Limits.** None.

### `from` variants and `#[display]`

Passes: `from_display`, `from_attribute`. Reverse rule: `from_display`. [Problem](problems/05-manual-impl.md), [guide](docs/guide/from-display.md).

**Syntax.** In an enum. Under `#[display]` and `#[sugared]`, `#[from]` on the field takes the place of `from`:

```text
Variant = ( "#[display(" LITERAL ")]" )? IDENT ( "(" "from"? Type ")" | other fields )
```

The string names fields: `{0}` and `{}` a tuple field, `{name}` a named field, each with an optional `:spec`.

**Expansion.** An `impl From<T>` for each `from` variant. When variants have `#[display]`, an `impl Display` with one `write!` for each variant, and an empty `impl Error`. An enum that derives `Display` keeps its `#[display]` attributes for that derive, and one that derives `Error` gets no `impl Error`.

```rustx
#[derive(Debug)]
enum LoadError {
    #[display("io: {0}")]
    Io(from io::Error),
    #[display("no {name}")]
    Missing { name: String },
}
```

```rust
#[derive(Debug)]
enum LoadError {
    Io(io::Error),
    Missing { name: String },
}
impl ::core::convert::From<io::Error> for LoadError {
    fn from(__rustx_value: io::Error) -> Self {
        Self::Io(__rustx_value)
    }
}
impl ::core::fmt::Display for LoadError {
    fn fmt(&self, __rustx_f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
        match self {
            Self::Io(__rustx_arg0) => ::core::write!(__rustx_f, "io: {0}", __rustx_arg0),
            Self::Missing { name: __rustx_arg0, .. } => {
                ::core::write!(__rustx_f, "no {0}", __rustx_arg0)
            }
        }
    }
}
impl ::std::error::Error for LoadError {}
```

**Errors.**

```text errors
`from` needs a tuple variant with exactly one field, as in `Io(from io::Error)`
`#[from]` needs a tuple variant with exactly one field, as in `Io(#[from] io::Error)`
`#[from]` goes on the variant's field, as in `Io(#[from] io::Error)`
`#[from]` takes no arguments
`…` already converts from this type; `from` takes each type once
expected one format string, as in `#[display("io error: {0}")]`
`…` has no `#[display(..)]`, but other variants do; every variant needs one
`…` names no field of `…`
`…`: width and precision arguments (`$`, `.*`) are not supported in `#[display]`; write them as numbers
```

**Limits.** The impls add no bounds, so a generic enum states what `Display` and `Error` need. `Error` has no `source()` and needs `Debug`. Types are compared as written, so `io::Error` and `std::io::Error` meet only in rustc's error about conflicting impls. `from (A, B)` and `from ::a::B` read as a type named `from`. In an enum that derives `Error` or `From`, `#[from]` belongs to that derive.

### `#[delegate]` fields

Passes: `delegate`. Reverse rule: `delegate`. [Problem](problems/07-trait-delegation.md), [guide](docs/guide/delegate.md).

**Syntax.** On a field of a struct:

```text
"#[delegate(" Delegated ( "," Delegated )* ")]"
Delegated = Path ( "{" trait items "}" )? ( "," "except(" IDENT ( "," IDENT )* ")" )?
```

**Expansion.** An `impl` of each trait follows the struct and forwards the required items to the field. The items come from the list in the attribute, from a trait the input declares, or from the built-in list: `Read`, `Write`, `BufRead`, `Seek`, `Iterator`, `DoubleEndedIterator`, `Display`, `Debug` and `Hash`. With `except(..)`, the other items are added to the `impl` of that trait written by hand next to the struct.

```rustx
struct Label(u8, #[delegate(Display)] String);
```

```rust
struct Label(u8, String);
impl ::core::fmt::Display for Label {
    #[inline]
    fn fmt(&self, __rustx_arg0: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
        ::core::fmt::Display::fmt(&self.1, __rustx_arg0)
    }
}
```

**Errors.**

```text errors
`#[delegate(..)]` needs at least one trait, as in `#[delegate(Read)]`
`#[delegate(..)]` works on struct fields, not on fields of …
`#[delegate]` does not know the methods of `…`: it is neither in the built-in list of std traits nor declared in this input; list them: `… { fn method(&self); }`
several traits named `…` are declared in this input; list the methods to forward: `… { fn method(&self); }`
`…` has generic parameters; list the methods to forward with the arguments filled in: `…<..> { fn method(&self); }`
`…` is an `unsafe trait` and cannot be delegated automatically; write `unsafe impl …` by hand
`…` is already delegated to field `…` of `…`; a trait has one impl
`…` takes no `self`, so it cannot be forwarded to a field
only `self`, `&self` and `&mut self` methods are delegated
generic associated types are not delegated; implement the trait by hand
`except(..)` must follow the trait it applies to, as in `Write, except(write)`
`except(..)` needs the methods implemented by hand
`except(..)` needs a hand-written `impl … for …` next to the struct
`…` is not a forwarded method of `…`
`…` is written by hand and also delegated; add it to `except(..)`
```

**Limits.** Provided methods are inherited, not forwarded, so they go through the methods of the wrapper. The `impl` written by hand is matched by the last path segments of its trait and type. Generic methods are called without generic arguments, so their parameters must follow from the arguments.

### `#[data]` structs

Passes: `data`. Reverse rule: `data`. [Problem](problems/08-constructors-getters.md), [guide](docs/guide/data.md).

**Syntax.** On a struct with named fields, and on its fields:

```text
"#[data]" | "#[data(" Flag ( "," Flag )* ")]"
Flag  = "setters" | "with" | "builder"
Field = ( "#[default(" Expr ")]" )? a named field
```

**Expansion.** An `impl` follows the struct:

- `new` takes every field without a default, in order. A default is written `#[default(expr)]` or, inside `sugar!`, `field: T = expr`.
- Each field gets a getter of its name: by value for a primitive or a shared reference, `&str` for a `String`, `&T` otherwise.
- `setters` adds `set_<field>`, `with` adds `with_<field>`.
- `builder` adds `builder()` and a struct `<Name>Builder`, whose `build` returns `Result<Name, &'static str>` and fails on a missing field without a default.

```rustx
#[data]
struct User {
    name: String,
    #[default(18)]
    age: u8,
}
```

```rust
struct User {
    name: String,
    age: u8,
}
#[allow(dead_code)]
impl User {
    pub fn new(name: String) -> Self {
        Self { name, age: 18 }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn age(&self) -> u8 {
        self.age
    }
}
```

**Errors.**

```text errors
`#[data]` needs a struct with named fields, not …
unknown `#[data]` flag; expected `setters`, `with` or `builder`
`#[data]` is given twice
`#[default]` on a `#[data]` field needs a value: `#[default(expr)]`
a field takes one `#[default(..)]`
a field takes `#[default(..)]` or `= value`, not both
`…` is already declared next to `…`, so `#[data(builder)]` cannot add it
a field named `…` collides with the `…` method `#[data(builder)]` adds
```

**Limits.** `Copy` is judged by the written type, so a `Copy` type of the user gets a `&T` getter. `#[cfg]` on a field is not carried over to the generated code.

### `#[newtype]` structs

Passes: `newtype`. Reverse rule: `newtype`. [Problem](problems/20-newtypes.md), [guide](docs/guide/newtype.md).

**Syntax.** On a tuple struct with one field:

```text
"#[newtype]" | "#[newtype(" Flag ( "," Flag )* ")]"
Flag = "deref" | "as_ref" | "display" ( "=" LITERAL )? | "from_str" | "from" | "into"
     | "add" | "sub" | "mul" | "div" | "rem" | "validate" "=" Path
```

**Expansion.** An `impl` with `new` follows the struct, and one `impl` for each flag:

- `deref` and `as_ref` lend `str` for a `String`, `[T]` for a `Vec<T>` and the inner type otherwise. There is no `DerefMut`.
- `display` forwards to the inner value with its formatter flags, or writes the string given.
- `from_str` parses the inner value.
- `from` converts from the inner type, `into` converts to it.
- The operators work on two values of the newtype.
- `validate = f` makes `new` return `Result<Self, E>` after calling `f(&inner)`, and `from_str` go through `new`. `E` is read from the signature of `f`, which must be declared in the same item list.

```rustx
#[newtype(deref, into)]
struct UserId(u64);
```

```rust
struct UserId(u64);
#[allow(dead_code)]
impl UserId {
    pub fn new(__rustx_inner: u64) -> Self {
        Self(__rustx_inner)
    }
}
impl ::core::ops::Deref for UserId {
    type Target = u64;
    fn deref(&self) -> &u64 {
        &self.0
    }
}
impl ::core::convert::From<UserId> for u64 {
    fn from(__rustx_value: UserId) -> Self {
        __rustx_value.0
    }
}
```

**Errors.**

```text errors
`#[newtype]` needs a tuple struct with one field, not …
unknown `#[newtype]` flag; expected `deref`, `as_ref`, `display`, `from_str`, `from`, `into`, `add`, `sub`, `mul`, `div`, `rem` or `validate`
`#[newtype]` is given twice
`display` takes a format string: `display = "{} m"`
`validate` needs a function: `validate = check`
`validate` needs a function declared next to the struct, as in `validate = check`, so `new` can name its error type
a `validate` function returns `Result<(), E>`
`…` would build a `…` that `validate` never checked; … cannot be combined with `validate`
```

**Limits.** The impls add no bounds, so a generic newtype states what its flags need, such as `T: Display`.

### `#[variants]` enums

Passes: `variants`. Reverse rule: none. [Problem](problems/24-enum-variants.md), [guide](docs/guide/variants.md).

**Syntax.** On an enum:

```text
"#[variants]" | "#[variants(" Flag ( "," Flag )* ")]"
Flag = "as_mut" | "into" | "all"
```

**Expansion.** An `impl` follows the enum. Every variant gets `is_<variant>`, and every variant with fields `as_<variant>`, which returns an `Option` of a reference, or of a tuple of references for several fields. `as_mut` adds `as_<variant>_mut`, `into` adds `into_<variant>`, and `all` adds both. The methods have the visibility of the enum.

```rustx
#[variants]
enum Event {
    Key(char),
    Quit,
}
```

```rust
enum Event {
    Key(char),
    Quit,
}
#[allow(dead_code)]
impl Event {
    #[inline]
    fn is_key(&self) -> bool {
        ::core::matches!(self, Self::Key(..))
    }
    #[inline]
    fn as_key(&self) -> ::core::option::Option<&char> {
        match self {
            Self::Key(__rustx_v0) => ::core::option::Option::Some(__rustx_v0),
            _ => ::core::option::Option::None,
        }
    }
    #[inline]
    fn is_quit(&self) -> bool {
        ::core::matches!(self, Self::Quit)
    }
}
```

**Errors.**

```text errors
`#[variants]` goes on an enum, not …
unknown `#[variants]` flag `…`; expected `as_mut`, `into`, or `all`
`#[variants]` is given twice
variant `…` maps to `…`, colliding with `…`
```

**Limits.** None.

### `#[dyn]` traits

Passes: `dyn_traits`. Reverse rule: none. [Problem](problems/14-async-traits.md), [guide](docs/guide/dyn-traits.md).

**Syntax.** On a trait at module scope:

```text
"#[dyn]" | "#[dyn(" IDENT ")]"
```

**Expansion.** The attribute of the `dynosaur` crate, reached through `rustx`. It generates a type, by default `Dyn` and the name of the trait, to use in place of `dyn Trait`. The type has the visibility of the trait, and values become it through its constructors, such as `DynStore::from_ref(&store)`.

```rustx
#[dyn]
pub trait Store {
    async fn get(&self) -> u8;
}
```

```rust
#[::rustx::dynosaur::dynosaur(pub DynStore = dyn(box)Store)]
pub trait Store {
    async fn get(&self) -> u8;
}
```

**Errors.**

```text errors
expected `#[dyn]` or `#[dyn(DynName)]`, where `DynName` names the dyn type
`#[dyn]` is given twice
`#[dyn]` goes on a trait, to make it usable as a dyn type
`#[dyn]` traits must be declared at module scope, not inside a function or block body
`#[dyn]` cannot be used on a trait with a raw identifier name
`#[dyn(..)]` does not support raw identifier names
`#[dyn]` needs the `dyn` feature of `rustx`: `rustx = { version = "..", features = ["dyn"] }`
```

**Limits.** Works only in `sugar!` and `.rustx` files, because rustc rejects `#[dyn]` before an attribute macro sees the item. It needs the `dyn` feature of `rustx`, and the dependency must keep the name `rustx`. `dyn Trait` and `~Trait` are not rewritten to the generated type.

### Capture lists

Passes: `capture_lists`. Reverse rule: `capture_lists`. [Problem](problems/11-closure-clones.md), [guide](docs/guide/capture-lists.md).

**Syntax.** Where a closure may stand:

```text
"async"? "move" "[" Capture ( "," Capture )* ","? "]" a closure without "move"
Capture = IDENT ( "." IDENT GenericArgs? "(" Arguments ")" )*
```

**Expansion.** A block with one `let` for each capture, named after the variable the capture starts with, and the `move` closure.

```rustx
fn greeter(name: Arc<String>) -> impl Fn() -> String {
    move[name.clone()] || format!("hello {name}")
}
```

```rust
fn greeter(name: Arc<String>) -> impl Fn() -> String {
    {
        let name = name.clone();
        move || format!("hello {name}")
    }
}
```

**Errors.**

```text errors
a capture list needs at least one capture; without captures write `move ||`
a capture is named after the variable it starts with (`a.clone()` binds `a`); bind this value with `let` before the closure and capture that
`…` is already captured in this list
`move[..]` must be followed by a closure: `move[..] |args| body`, or `async move[..] |args| body` for an async closure
```

**Limits.** `Arc::clone(&a)`, `self.cfg.clone()` and `&a` are not captures.

### String interpolation

Passes: `string_interp`. Reverse rule: none. [Problem](problems/22-string-interpolation.md), [guide](docs/guide/string-interpolation.md).

**Syntax.** Where an expression may stand, with a string literal that is raw or not:

```text
"$" LITERAL, in which "{" Expr ( ":" format spec )? "}" is a value, and "{{" and "}}" are braces
```

**Expansion.** `format!` with the expressions as arguments, in order. They may hold other sugar.

```rustx
fn line(user: &User, a: f64) -> String {
    $"hello {user.name}, total = {a + 1.0:.2}"
}
```

```rust
fn line(user: &User, a: f64) -> String {
    ::std::format!("hello {}, total = {:.2}", user.name, a + 1.0)
}
```

**Errors.**

```text errors
unclosed `{` in interpolated string; write `{{` for a literal `{`
unmatched `}` in interpolated string; write `}}` for a literal `}`
expected an expression inside `{..}` in interpolated string
expected a single expression inside `{..}` in interpolated string
invalid expression `…` in interpolated string: …
unterminated string literal inside interpolated expression
```

**Limits.** The first `:` outside brackets, strings and `::` starts the format spec.

### Pipe operator

Passes: `pipe`. Reverse rule: none. [Problem](problems/23-pipe-operator.md), [guide](docs/guide/pipe-operator.md).

**Syntax.** Where an expression may stand:

```text
Expr ( "|>" Stage ( "?" | ".await" )* )+
Stage = Path | a call, with at most one argument "_" | a closure | "(" Expr ")"
```

**Expansion.** The value goes into the stage on its right: as the only argument of a path, closure or expression in parentheses, in the place of `_` in a call, and as the first argument of a call without `_`. A `?` or `.await` applies to the result of its stage.

```rustx
fn process(raw: &str) -> Result<i32, Error> {
    raw |> parse? |> double |> clamp(0, _, 10) |> Ok
}
```

```rust
fn process(raw: &str) -> Result<i32, Error> {
    Ok(clamp(0, double(parse(raw)?), 10))
}
```

**Errors.**

```text errors
expected an expression before `|>`
expected a function, closure, or call after `|>`
a pipe stage may use `_` at most once
```

**Limits.** A method call after a stage applies to its result: `x |> f.len()` is `f(x).len()`. The bodies of `macro_rules!` definitions are not rewritten.

## Type prefixes

`iter`, `rc`, `weak` and `shared` are ordinary identifiers, so they are type sugar only when both of these hold:

1. They stand in a type position: after `->`, a single `:`, `<`, `,` inside `<..>`, `=` in `Item = ..` or a `type` alias, or after `&`, `&mut`, `&'a`, `*const`, `*mut` or another prefix in a type position.
2. A token follows that cannot follow a name in valid Rust: an identifier, or `~`. After `->` or another prefix, `(`, `[`, `&` and `*` count too.

The type after the prefix ends where the type after `&` would end. At the start of a group and after `,` outside `<..>` (tuple types, tuple fields, parameters of fn pointers) write the plain type: `f(rc x)` there is the [value](#rc-and-weak).

## Conversion contract

`rustx-cli sugar <file.rs>` prints the file with plain Rust rewritten into sugar. It guarantees:

1. **The same code.** The result expands back to the tokens of the input. Two differences are allowed, because neither changes the meaning: a path to a std item may be spelled in any way that the file gives one meaning (`Rc`, `std::rc::Rc`, `::std::rc::Rc`), and the trailing commas that rustfmt writes may be missing. The tool checks this for every edit, and drops an edit that fails the check.
2. **The same text elsewhere.** Only the bytes of an edit change. Comments and layout outside survive byte for byte, and a comment inside the code an edit would remove keeps that code as written.
3. **All or nothing.** Edits that keep the meaning only together, such as a default and its calls, are made together or not at all.
4. **No change is a result.** A file without a shape that a rule knows comes back byte for byte.
5. **Errors instead of guesses.** A file that is not Rust, and a file in which expansion would already change the code as written, such as `var x` inside a macro call, are refused with the place.

It does not guarantee to find every place where sugar would fit. A rule fires only on the code that the item expands to, apart from the two differences above.

These items have no reverse rule, so the conversion never writes them:

| Item | Reason |
| --- | --- |
| [`shared` bindings](#shared-bindings) | They expand to `rustx::Shared`, not to `Arc<Mutex<T>>` with `.lock().unwrap()`. |
| [Return lifetimes](#return-lifetimes) | The lifetime has a generated name. Plain code names its own. |
| [`#[borrows]` types](#borrows-types) | The same. |
| [`#[widen]` conversions](#widen-conversions) | They expand to `<u32 as From<u16>>::from(x)`, not to `.into()` or `u32::from(x)`. |
| [`derive` presets](#derive-presets) | The rule would have to invent a name. |
| [`#[variants]` enums](#variants-enums) | There is no rule yet. |
| [`#[dyn]` traits](#dyn-traits) | The rule would fit only code that already uses `dynosaur` by hand. |
| [String interpolation](#string-interpolation) | There is no rule yet. |
| [Pipe operator](#pipe-operator) | There is no rule yet. |

Parts of two other items are never written either: `throw`, which expands to `Err(Into::into(e))`, and named arguments.
