// End-to-end compile-and-run checks for audited pass fixes and cross-pass compositions.

rustx::sugar! {
    use std::collections::HashMap;
    use std::fmt::Debug;
    use std::hash::Hash;

    // 1. Valid Rust preserved: non-leading closures, struct literal comparisons, HRTB `throws`,
    //    match guards binding `derive` / `bound`, local shadowing of free `fn`.
    fn apply_ref(f: &dyn Fn(u8, u8) -> u8) -> u8 {
        f(2, 3)
    }

    struct Flags {
        f: bool,
        g: bool,
    }

    struct Holder {
        b: u8,
    }

    #[allow(non_camel_case_types)]
    trait throws {}
    struct OkVal;
    impl throws for OkVal {}
    fn hrtb_throws() -> impl for<'a> throws {
        OkVal
    }

    fn takes_string(s: String) -> usize {
        s.len()
    }

    fn shadowed_call(takes_string: fn(&str) -> usize) -> usize {
        takes_string("abc")
    }

    fn guard_names(x: u8) -> u8 {
        let a = match x {
            derive if derive > 0 => derive,
            _ => 0,
        };
        let b = match x {
            bound if bound > 1 => bound,
            _ => 0,
        };
        a + b
    }

    // 2. Named args with turbofish commas + lazy division default.
    fn with_map(m: HashMap<u8, u8> = HashMap::new(), divisor: u8 = 0, q: u8 = 10 / divisor) -> (usize, u8) {
        (m.len(), q)
    }

    // 3. `#[borrows]` composed with `#[newtype]` and `#[data(builder)]`.
    #[borrows]
    #[newtype(deref, as_ref, into)]
    pub struct Name(&str);

    #[borrows]
    #[data(builder)]
    pub struct Line {
        text: &str,
    }

    // 4. `inline_bounds` nested args + ADT bound inheritance + default param.
    struct Cache<K: Eq + Hash, V: Clone> {
        map: HashMap<K, V>,
    }

    fn inspect_cache(c: &Cache<K: Debug, V>) -> usize {
        c.map.len()
    }

    fn defaulted_generic(x: T: Default = T::default()) -> T {
        x
    }

    // 5. `#[delegate]` on local traits using inline bounds, `into`, and `&from`.
    trait Sink {
        fn send(&self, x: T: Clone) -> T;
    }

    trait Picker {
        fn pick(&self, xs: &[u8]) -> &from(xs) u8;
    }

    struct Real;

    impl Sink for Real {
        fn send(&self, x: T: Clone) -> T {
            x.clone()
        }
    }

    impl Picker for Real {
        fn pick(&self, xs: &[u8]) -> &from(xs) u8 {
            &xs[0]
        }
    }

    struct Wrapper<S: Sink + Picker> {
        #[delegate(Sink, Picker)]
        inner: S,
    }

    // 6. `shared` `else if let` does not deadlock when the outer `if` calls a helper,
    //    and destructuring assignments mark the binding as written.
    #[derive(Default)]
    struct Counter {
        n: u32,
        opt: Option<u32>,
    }

    fn bump(s: &shared Counter) {
        s.lock().n += 1;
    }

    fn non_deadlocking_else_if_let(cond: bool) -> u32 {
        shared s = Counter { n: 10, opt: Some(5) };
        if cond {
            bump(&s);
        } else if let Some(v) = s.opt {
            s.n += v;
        }
        let other;
        (s.n, other) = (s.n + 1, 2);
        s.n + other
    }

    fn run_all() {
        assert_eq!(apply_ref(&|a: u8, b: u8| a + b), 5);
        let h = Holder { b: 1 };
        let flags = Flags { f: h.b < 2, g: 4 > (3) };
        assert!(flags.f && flags.g);
        let _ = hrtb_throws();
        assert_eq!(shadowed_call(|s| s.len()), 3);
        assert_eq!(guard_names(3), 6);

        assert_eq!(with_map(m: HashMap::<u8, u8>::new(), divisor: 0, q: 7), (0, 7));

        let name = Name::new("ada");
        assert_eq!(*name, "ada");
        let raw: &str = name.into();
        assert_eq!(raw, "ada");

        let line = Line::builder().text("hello").build().unwrap();
        assert_eq!(line.text(), "hello");

        let cache: Cache<&str, u8> = Cache { map: HashMap::new() };
        assert_eq!(inspect_cache(&cache), 0);
        assert_eq!(defaulted_generic::<u32>(), 0);

        let w = Wrapper { inner: Real };
        assert_eq!(w.send(42u8), 42u8);
        assert_eq!(*w.pick(&[9, 8]), 9);

        assert_eq!(non_deadlocking_else_if_let(true), 14);
        assert_eq!(non_deadlocking_else_if_let(false), 18);
    }
}

fn main() {
    run_all();
}
