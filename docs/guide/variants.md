# `#[variants]` enum helpers

`#[variants]` generates `is_<variant>` predicates and `as_<variant>` reference extractors for every variant of an enum, and optionally `as_<variant>_mut` (`as_mut`), `into_<variant>` (`into`), or both (`all`). Works in `sugar!`, under `#[sugared]`, and as the standalone `#[rustx::variants]` attribute macro. Problem: [24, Enum variant predicates and extractors](../../problems/24-enum-variants.md).

```rust
#[rustx::variants(all)]
#[derive(Debug, PartialEq)]
pub enum Event {
    Click { x: u32, y: u32 },
    Key(char),
    Quit,
}

let mut ev = Event::Click { x: 1, y: 2 };
assert!(ev.is_click());
assert_eq!(ev.as_click(), Some((&1, &2)));
if let Some((x, _)) = ev.as_click_mut() {
    *x = 10;
}
assert_eq!(ev.into_click(), Some((10, 2)));
assert!(Event::Quit.is_quit());
```

Becomes:

```rust
#[derive(Debug, PartialEq)]
pub enum Event {
    Click { x: u32, y: u32 },
    Key(char),
    Quit,
}

#[allow(dead_code)]
impl Event {
    #[inline]
    pub fn is_click(&self) -> bool {
        ::core::matches!(self, Self::Click { .. })
    }
    #[inline]
    pub fn as_click(&self) -> ::core::option::Option<(&u32, &u32)> {
        match self {
            Self::Click { x: __rustx_v0, y: __rustx_v1 } => ::core::option::Option::Some((__rustx_v0, __rustx_v1)),
            _ => ::core::option::Option::None,
        }
    }
    // plus `as_click_mut`, `into_click`, `is_key`, `as_key`, `as_key_mut`, `into_key`, `is_quit`
}
```

Unit variants get only `is_<variant>`. Single-field variants return `Option<&T>` / `Option<&mut T>` / `Option<T>`; multi-field tuple and struct variants return tuples of references or values in field order. Generated methods inherit the enum's visibility, generics, `where` clause, and both enum- and variant-level `#[cfg(..)]` attributes.

## Limits

- `#[variants]` goes on an `enum` only; structs, unions, duplicate attributes, unknown flags, and variants whose `snake_case` names collide are reported as errors.
