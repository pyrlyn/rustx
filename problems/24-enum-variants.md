# Enum variant predicates and extractors

## As is (Rust)

```rust
pub enum Event {
    Click { x: u32, y: u32 },
    Key(char),
    Quit,
}

impl Event {
    pub fn is_click(&self) -> bool { matches!(self, Self::Click { .. }) }
    pub fn as_click(&self) -> Option<(&u32, &u32)> {
        match self { Self::Click { x, y } => Some((x, y)), _ => None }
    }
    pub fn is_key(&self) -> bool { matches!(self, Self::Key(..)) }
    pub fn as_key(&self) -> Option<&char> {
        match self { Self::Key(c) => Some(c), _ => None }
    }
    pub fn is_quit(&self) -> bool { matches!(self, Self::Quit) }
}
```

## Desired (sugar)

```rust
#[variants]
pub enum Event {
    Click { x: u32, y: u32 },
    Key(char),
    Quit,
}
```

## Implementation

AST pass (`passes/variants.rs`) usable inside `sugar!`, under `#[sugared]`, and as the standalone `#[rustx::variants]` attribute macro (valid Rust syntax).

- Bare `#[variants]` generates `is_<snake>(&self) -> bool` for every variant and `as_<snake>(&self) -> Option<...>` for every payload variant (`Option<&T>` for one field, `Option<(&T1, &T2, ...)>` for multiple fields).
- `#[variants(as_mut)]` adds `as_<snake>_mut(&mut self) -> Option<...>`.
- `#[variants(into)]` adds `into_<snake>(self) -> Option<...>`.
- `#[variants(all)]` enables both `as_mut` and `into`.
- Generated methods inherit the enum's visibility, generics, `where` clause, and both enum- and variant-level `#[cfg(..)]` attributes. Composes with `#[borrows]`.

## Detailed example

### As is (valid Rust)

```rust
#[derive(Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Text(String),
    Pair { key: String, value: i64 },
}

impl Value {
    pub fn is_null(&self) -> bool { matches!(self, Self::Null) }
    pub fn is_int(&self) -> bool { matches!(self, Self::Int(..)) }
    pub fn as_int(&self) -> Option<&i64> {
        match self { Self::Int(v) => Some(v), _ => None }
    }
    pub fn into_int(self) -> Option<i64> {
        match self { Self::Int(v) => Some(v), _ => None }
    }
    pub fn is_text(&self) -> bool { matches!(self, Self::Text(..)) }
    pub fn as_text(&self) -> Option<&String> {
        match self { Self::Text(s) => Some(s), _ => None }
    }
    pub fn into_text(self) -> Option<String> {
        match self { Self::Text(s) => Some(s), _ => None }
    }
    pub fn is_pair(&self) -> bool { matches!(self, Self::Pair { .. }) }
    pub fn as_pair(&self) -> Option<(&String, &i64)> {
        match self { Self::Pair { key, value } => Some((key, value)), _ => None }
    }
    pub fn into_pair(self) -> Option<(String, i64)> {
        match self { Self::Pair { key, value } => Some((key, value)), _ => None }
    }
}
```

### Desired (Rustx)

```rust
#[rustx::variants(into)]
#[derive(Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Text(String),
    Pair { key: String, value: i64 },
}
```

### What changed

- Mirrors `#[data]` (problem 08) for enums: eliminates repetitive `is_*` / `as_*` / `as_*_mut` / `into_*` match arms while staying plain Rust with no runtime dependency.
- Composes with iterator pipelines (`.filter(Event::is_click)`, `.filter_map(Value::into_int)`).
