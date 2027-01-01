# Moving a crate to rustx

[`rustx-cli sugar`](cli.md#sugar-move-plain-rust-onto-sugar) rewrites plain Rust into sugar. It edits only code that a sugar item expands back to exactly, so the result means the same as the input. Everything else, comments and layout included, stays byte for byte.

## Workflow

Move one file at a time, and start from a commit where the crate's tests pass.

1. Convert the file and read the result:

   ```sh
   rustx-cli sugar src/stats.rs > src/stats.rustx
   diff src/stats.rs src/stats.rustx
   ```

2. Look at the Rust it stands for. `expand` prints it with full std paths and without comments:

   ```sh
   rustx-cli expand src/stats.rustx
   ```

3. Put the sugar into the crate. Either keep the `.rustx` file and desugar it [from `build.rs`](build-rs.md), or paste the text into [`sugar! { .. }`](sugar-macro.md) in the `.rs` file. Inner attributes and `//!` docs stay outside both.
4. Run the crate's tests. They run the expanded code, so they check the move.
5. Add more sugar by hand where the conversion stopped, and run the tests again.

The skill [rustx-migrate](../../skills/rustx-migrate/SKILL.md) describes the same work for a coding agent.

A file that already contains sugar-like code, such as `var x` inside a macro call, is refused with an error that names the place.

## What is converted

Each example is a whole file and what `rustx-cli sugar` prints for it. Other rules can apply to the same file: a `let mut` in any of them becomes `var`.

### `var` bindings

`let mut` on a plain binding becomes `var`. Details: [var.md](var.md).

```rust
pub fn total(prices: &[u32]) -> u32 {
    let mut sum = 0;
    for price in prices {
        sum += price;
    }
    sum
}
```

Becomes:

```rust
rustx::sugar! {
    pub fn total(prices: &[u32]) -> u32 {
        var sum = 0;
        for price in prices {
            sum += price;
        }
        sum
    }
}
```

### Method generics

The `::` of a turbofish on a method call goes. Details: [turbofish.md](turbofish.md).

```rust
pub fn numbers(text: &str) -> Vec<u32> {
    text.split(',')
        .filter_map(|part| part.trim().parse::<u32>().ok())
        .collect::<Vec<u32>>()
}
```

Becomes:

```rust
rustx::sugar! {
    pub fn numbers(text: &str) -> Vec<u32> {
        text.split(',')
            .filter_map(|part| part.trim().parse<u32>().ok())
            .collect<Vec<u32>>()
    }
}
```

### `rc` values, types and borrows

`Rc<RefCell<T>>`, `Weak<RefCell<T>>` and `Rc::new(RefCell::new(e))` get their short forms. Borrows the sugar adds back by itself go, all of a binding's or none. Details: [rc.md](rc.md).

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

pub struct Node {
    pub names: Vec<String>,
    pub parent: Option<Weak<RefCell<Node>>>,
    pub children: Vec<Rc<RefCell<Node>>>,
}

pub fn leaf(name: String) -> Rc<RefCell<Node>> {
    let node = Rc::new(RefCell::new(Node { names: Vec::new(), parent: None, children: Vec::new() }));
    node.borrow_mut().names.push(name);
    node
}
```

Becomes:

```rust
rustx::sugar! {
    use std::cell::RefCell;
    use std::rc::{Rc, Weak};

    pub struct Node {
        pub names: Vec<String>,
        pub parent: Option<weak Node>,
        pub children: Vec<rc Node>,
    }

    pub fn leaf(name: String) -> rc Node {
        let node = rc Node { names: Vec::new(), parent: None, children: Vec::new() };
        node.names.push(name);
        node
    }
}
```

### Boxed trait objects

Only a box with `+ Send + Sync` is what `~` writes. Details: [boxed-traits.md](boxed-traits.md).

```rust
pub trait Sink {
    fn write(&self, line: &str);
}

pub struct Bus {
    pub sinks: Vec<Box<dyn Sink + Send + Sync>>,
}
```

Becomes:

```rust
rustx::sugar! {
    pub trait Sink {
        fn write(&self, line: &str);
    }

    pub struct Bus {
        pub sinks: Vec<~Sink>,
    }
}
```

### `iter T` returns

Only `impl Iterator` with `+ '_` is what `iter` writes. Details: [iter.md](iter.md).

```rust
pub struct Topics {
    names: Vec<String>,
}

impl Topics {
    pub fn names(&self) -> impl Iterator<Item = &String> + '_ {
        self.names.iter()
    }
}
```

Becomes:

```rust
rustx::sugar! {
    pub struct Topics {
        names: Vec<String>,
    }

    impl Topics {
        pub fn names(&self) -> iter &String {
            self.names.iter()
        }
    }
}
```

### String literals into `String`

`String::from("..")` becomes the literal where a `String` is written as the expected type. Details: [string-literals.md](string-literals.md).

```rust
pub struct Contact {
    pub name: String,
    pub tags: Vec<String>,
}

pub fn ann() -> Contact {
    Contact {
        name: String::from("Ann"),
        tags: vec![String::from("work")],
    }
}
```

Becomes:

```rust
rustx::sugar! {
    pub struct Contact {
        pub name: String,
        pub tags: Vec<String>,
    }

    pub fn ann() -> Contact {
        Contact {
            name: "Ann",
            tags: vec!["work"],
        }
    }
}
```

### `into T` parameters

The conversion must be spelled `Into::into(x)`. A parameter converted with `.into()` stays. Details: [into-params.md](into-params.md).

```rust
pub struct Tag(String);

pub fn tag(name: impl Into<String>) -> Tag {
    let name: String = Into::into(name);
    Tag(name)
}
```

Becomes:

```rust
rustx::sugar! {
    pub struct Tag(String);

    pub fn tag(name: into String) -> Tag {
        Tag(name)
    }
}
```

### `throws`

A fn returning `Result<T, E>` whose tail is `Ok(..)`. Any other tail keeps the fn as written. Details: [throws.md](throws.md).

```rust
pub fn sum(text: &str) -> Result<u32, std::num::ParseIntError> {
    let mut sum = 0;
    for part in text.split(',') {
        sum += part.parse::<u32>()?;
    }
    Ok(sum)
}
```

Becomes:

```rust
rustx::sugar! {
    pub fn sum(text: &str) -> u32 throws std::num::ParseIntError {
        var sum = 0;
        for part in text.split(',') {
            sum += part.parse<u32>()?;
        }
        sum
    }
}
```

### Parameter defaults

An `Option<T>` parameter unwrapped at the top of the body. Calls in the same file change with it. Details: [param-defaults.md](param-defaults.md).

```rust
pub fn connect(host: &str, port: Option<u16>) -> String {
    let port: u16 = port.unwrap_or(5432);
    format!("{host}:{port}")
}

pub fn both() -> [String; 2] {
    [connect("db", None), connect("db", Some(6432))]
}
```

Becomes:

```rust
rustx::sugar! {
    pub fn connect(host: &str, port: u16 = 5432) -> String {
        format!("{host}:{port}")
    }

    pub fn both() -> [String; 2] {
        [connect("db"), connect("db", 6432)]
    }
}
```

### Inline bounds

A generic that exactly one parameter uses moves to that parameter. The `where` list must not end in a comma, so a multi-line `where` as rustfmt writes it stays. Details: [inline-bounds.md](inline-bounds.md).

```rust
use std::fmt::Debug;

pub fn show<T>(value: T) where T: Clone + Debug {
    println!("{:?}", value.clone());
}
```

Becomes:

```rust
rustx::sugar! {
    use std::fmt::Debug;

    pub fn show(value: T: Clone + Debug) {
        println!("{:?}", value.clone());
    }
}
```

### Field defaults

The `impl Default` after the struct goes, and `..Default::default()` becomes `..`. Details: [field-defaults.md](field-defaults.md).

```rust
pub struct Config {
    pub host: String,
    pub port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: Into::into("127.0.0.1"),
            port: 8080,
        }
    }
}

pub fn public() -> Config {
    Config {
        host: String::from("0.0.0.0"),
        ..Default::default()
    }
}
```

Becomes:

```rust
rustx::sugar! {
    pub struct Config {
        pub host: String = "127.0.0.1",
        pub port: u16 = 8080,
    }

    pub fn public() -> Config {
        Config {
            host: "0.0.0.0",
            ..
        }
    }
}
```

### `bound` presets

A trait with supertraits only and its blanket impl. The impl must use the parameter name the sugar generates. Details: [bound-presets.md](bound-presets.md).

```rust
use std::hash::Hash;

pub trait Key: Clone + Eq + Hash {}
impl<__RustxSelf: ?Sized + Clone + Eq + Hash> Key for __RustxSelf {}
```

Becomes:

```rust
rustx::sugar! {
    use std::hash::Hash;

    pub bound Key = Clone + Eq + Hash;
}
```

### Capture lists

A block of `let a = a.clone();` bindings followed by a `move` closure. Details: [capture-lists.md](capture-lists.md).

```rust
use std::sync::Arc;

pub fn greeter(name: Arc<String>) -> impl Fn() -> String {
    let greet = {
        let name = name.clone();
        move || format!("hello {name}")
    };
    greet
}
```

Becomes:

```rust
rustx::sugar! {
    use std::sync::Arc;

    pub fn greeter(name: Arc<String>) -> impl Fn() -> String {
        let greet = move[name.clone()] || format!("hello {name}");
        greet
    }
}
```

### `#[delegate]`

The impls after the struct forward every method of a trait to one field, with the argument names the sugar generates. Details: [delegate.md](delegate.md).

```rust
use std::fmt;

pub struct Label(u8, String);

impl fmt::Display for Label {
    #[inline]
    fn fmt(&self, __rustx_arg0: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.1, __rustx_arg0)
    }
}
```

Becomes:

```rust
rustx::sugar! {
    use std::fmt;

    pub struct Label(u8, #[delegate(Display)] String);
}
```

### `#[newtype]`

The struct is followed by the `new` and the flag impls the attribute generates. Details: [newtype.md](newtype.md).

```rust
use std::fmt;

pub struct UserId(u64);

#[allow(dead_code)]
impl UserId {
    pub fn new(__rustx_inner: u64) -> Self {
        Self(__rustx_inner)
    }
}

impl fmt::Display for UserId {
    fn fmt(&self, __rustx_f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, __rustx_f)
    }
}
```

Becomes:

```rust
rustx::sugar! {
    use std::fmt;

    #[newtype(display)]
    pub struct UserId(u64);
}
```

### `#[data]`

The struct is followed by exactly the constructor, getters, setters and builder the attribute generates. Details: [data.md](data.md).

```rust
pub struct User {
    id: u64,
    name: String,
}

#[allow(dead_code)]
impl User {
    pub fn new(id: u64, name: String) -> Self {
        Self { id, name }
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}
```

Becomes:

```rust
rustx::sugar! {
    #[data]
    pub struct User {
        id: u64,
        name: String,
    }
}
```

### `from` variants and `#[display]`

The `From`, `Display` and `Error` impls after the enum, with the names the sugar generates. Details: [from-display.md](from-display.md).

```rust
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Missing(String),
}

impl ::core::convert::From<std::io::Error> for LoadError {
    fn from(__rustx_value: std::io::Error) -> Self {
        Self::Io(__rustx_value)
    }
}

impl ::core::fmt::Display for LoadError {
    fn fmt(&self, __rustx_f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
        match self {
            Self::Io(__rustx_arg0) => ::core::write!(__rustx_f, "io: {0}", __rustx_arg0),
            Self::Missing(__rustx_arg0) => ::core::write!(__rustx_f, "missing {0}", __rustx_arg0),
        }
    }
}

impl ::std::error::Error for LoadError {}
```

Becomes:

```rust
rustx::sugar! {
    #[derive(Debug)]
    pub enum LoadError {
        #[display("io: {0}")]
        Io(from std::io::Error),
        #[display("missing {0}")]
        Missing(String),
    }
}
```

## What stays as written

A shape close to one above, but not exactly what the sugar expands to, stays. The reason is always the same: the expansion would differ from your code. Common cases:

- `x.into()` instead of `Into::into(x)`, and `"..".to_string()` instead of `String::from("..")`.
- `Box<dyn Trait>` without `+ Send + Sync`, and `impl Iterator<Item = T>` without `+ '_`.
- A `Result` fn whose tail is not `Ok(..)`.
- A hand-written `From`, `Display`, `new`, getter or forwarding impl. The generated ones name their arguments `__rustx_..`, so this conversion mostly helps with code that came out of `rustx-cli expand`.

Some sugar is never produced, because no plain Rust is what it expands to, or because the conversion would have to invent a name:

| Sugar | Why it is not produced |
| --- | --- |
| [`shared`](shared.md) | Expands to `rustx::Shared`, not to `Arc<Mutex<T>>` with `.lock().unwrap()`. |
| [`throw`](throws.md) | Expands to `Err(Into::into(e))`; plain code writes `Err(e)` or `Err(e.into())`. |
| [`#[widen]`](widen.md) | Expands to `<u32 as From<u16>>::from(x)`, not to `.into()` or `u32::from(x)`. |
| [`&from(x) T`](from-lifetimes.md) | Expands to a lifetime with a generated name; plain code names its own. |
| [`#[borrows]`](borrows.md) | The same: a lifetime with a generated name. |
| [`derive` presets](derive-presets.md) | The conversion would have to invent the preset's name. |
| [`#[dyn]`](dyn-traits.md) | Fits only code that already uses the `dynosaur` crate by hand. |

There is no rule yet for [string interpolation](string-interpolation.md), the [pipe operator](pipe-operator.md), [`#[variants]`](variants.md) and [named arguments](param-defaults.md). Add those by hand.
