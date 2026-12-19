//! Regression boundaries between token passes and typed literal conversion.
use quote::ToTokens;

#[test]
fn capture_lists_do_not_split_closure_parameters_into_named_arguments() {
    rustx_core::try_expand(
        "fn h(f: impl Fn(u8, u8) -> u8) {} fn f() { let c = 1; h(move[c] |a: u8, b: u8| a+b+c); }"
            .parse()
            .unwrap(),
    )
    .unwrap();
}

#[test]
fn string_defaults_and_given_arguments_both_allocate_owned_strings() {
    let expanded = rustx_core::try_expand(
        "fn greet(name: String = \"admin\") {} fn f() { greet(\"ann\"); }"
            .parse()
            .unwrap(),
    )
    .unwrap()
    .into_token_stream()
    .to_string();
    assert!(
        expanded.contains("String :: from (\"admin\")"),
        "{expanded}"
    );
    assert!(expanded.contains("String :: from (\"ann\")"), "{expanded}");
    assert!(expanded.contains("unwrap_or_else"), "{expanded}");
}

#[test]
fn valid_rust_preserved_across_audited_passes() {
    let cases = [
        // call_defaults/named: non-leading closures with typed parameters
        "fn g(f: fn(&dyn Fn(u8, u8) -> u8)) { f(&|a: u8, b: u8| a + b); }",
        // turbofish: struct literals and tuple assignments containing `<` and `>`
        "struct S { f: bool, g: bool } fn h(a: A, c: u8, d: u8, e: u8) { let _ = S { f: a.b < c, g: d > (e) }; let mut x = false; let _ = (a.b < c, x = d > (e)); }",
        // throws: HRTB return types mentioning a trait named `throws`
        "trait throws {} struct S; impl throws for S {} fn f() -> impl for<'a> throws { S }",
        // derive_presets / bound_presets: match arm guards binding `derive` or `bound`
        "fn f(x: u8) { match x { derive if derive > 0 => {} _ => {} } match x { bound if bound > 0 => {} _ => {} } }",
    ];
    for source in cases {
        let out = rustx_core::try_expand(source.parse().unwrap())
            .unwrap_or_else(|err| panic!("valid Rust failed to expand ({source}): {err}"))
            .into_token_stream()
            .to_string();
        let expected = syn::parse_str::<syn::File>(source)
            .unwrap()
            .into_token_stream()
            .to_string();
        assert_eq!(out, expected, "valid Rust changed: {source}");
    }
}

#[test]
fn local_shadowing_blocks_string_literal_and_widen_conversions() {
    let source = r#"
        fn f(s: String) {}
        fn g(f: fn(&str)) { f("hi"); }
        fn h(x: u64) {}
        #[widen]
        fn w(n: u32) {
            let h = |x: u32| x + 1;
            h(n);
        }
    "#;
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(!out.contains("String :: from"), "{out}");
    assert!(!out.contains("From <"), "{out}");
}

#[test]
fn named_args_handle_turbofish_commas() {
    let source = r"
        use std::collections::HashMap;
        fn f(m: HashMap<u8, u8> = HashMap::new()) {}
        fn g() { f(m: HashMap::<u8, u8>::new()); }
    ";
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(
        out.contains("Some (HashMap :: < u8 , u8 > :: new ())"),
        "{out}"
    );
}

#[test]
fn inline_bounds_composes_with_defaults_nested_args_and_adt_inheritance() {
    let source = r"
        use std::collections::HashMap;
        use std::fmt::Debug;
        use std::hash::Hash;

        struct Pair<A, B: From<A>> { a: A, b: B }
        struct Cache<K: Eq + Hash, V: Clone> { map: HashMap<K, V> }

        fn nested(p: Pair<Option<X: Clone>, B>) {}
        fn both(c: &Cache<K: Debug, V>) {}
        fn inside_bound(g: F: FnOnce() -> Result<u8, E: Debug>) {}
        fn with_default(x: T: Default = T::default()) {}
    ";
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(!out.contains("Option < X : Clone >"), "{out}");
    assert!(out.contains("K : Debug + Eq + Hash"), "{out}");
    assert!(out.contains("E : Debug"), "{out}");
    assert!(out.contains("Option < T >"), "{out}");
}

#[test]
fn borrows_composes_with_newtype_and_data_builder() {
    let source = r"
        #[borrows]
        #[newtype(deref, as_ref, into)]
        pub struct Name(&str);

        #[borrows]
        #[data(builder)]
        pub struct Line { text: &str }
    ";
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(
        out.contains("type Target = & '__rustx_borrows str"),
        "{out}"
    );
    assert!(
        out.contains("pub struct LineBuilder < '__rustx_borrows >"),
        "{out}"
    );
}

#[test]
fn nested_iter_prefix_keeps_anonymous_lifetime_inside_outer_wrapper() {
    let source = r"
        fn a(xs: &[&str]) -> shared iter &str { todo!() }
        fn b(xs: &[&str]) -> iter iter &str { todo!() }
    ";
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(
        out.contains("Shared < impl :: core :: iter :: Iterator < Item = & str > + '_ >"),
        "{out}"
    );
    assert!(
        out.contains("Item = impl :: core :: iter :: Iterator < Item = & str > + '_ > + '_"),
        "{out}"
    );
}

#[test]
fn delegate_composes_with_local_sugared_traits_and_rejects_unsafe_traits() {
    let source = r"
        trait Sink { fn send(&self, x: T: Clone); }
        trait Greeter { fn greet(&self, name: into String); }
        trait Picker { fn pick(&self, xs: &[u8]) -> &from(xs) u8; }
        struct W<S: Sink, G: Greeter, P: Picker> {
            #[delegate(Sink)] s: S,
            #[delegate(Greeter)] g: G,
            #[delegate(Picker)] p: P,
        }
    ";
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(
        out.contains("impl < S : Sink , G : Greeter , P : Picker > Sink for W"),
        "{out}"
    );
    assert!(
        out.contains("impl :: core :: convert :: Into < String >"),
        "{out}"
    );
    assert!(out.contains("'__rustx_from_xs"), "{out}");

    let err = rustx_core::try_expand(
        "unsafe trait Raw { fn get(&self) -> u8; } struct A<T: Raw> { #[delegate(Raw)] inner: T }"
            .parse()
            .unwrap(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("unsafe trait"), "{err}");
}

#[test]
fn param_defaults_preserve_cfg_and_keep_division_and_assignments_lazy() {
    let source = r"
        fn f(#[cfg(unix)] a: u8 = 1, b: u8 = 10 / a) -> u8 { b }
        fn g(mut a: u8 = 0, _b: () = a += 1) -> u8 { a }
    ";
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(out.contains("# [cfg (unix)] let a"), "{out}");
    assert!(out.contains("b . unwrap_or_else (| | 10 / a)"), "{out}");
    assert!(out.contains("unwrap_or_else (| | a += 1)"), "{out}");
}

#[test]
fn bound_preset_accepts_glued_equals_and_from_display_keeps_variant_cfg() {
    let source = r#"
        bound Ref ='static;
        bound Any =?Sized;
        #[derive(Debug)]
        pub enum E {
            #[cfg(unix)]
            #[display("io: {0}")]
            Io(from std::io::Error),
            #[display("other")]
            Other,
        }
    "#;
    let out = rustx_core::try_expand(source.parse().unwrap())
        .unwrap()
        .into_token_stream()
        .to_string();
    assert!(out.contains("trait Ref : 'static"), "{out}");
    assert!(out.contains("trait Any : ? Sized"), "{out}");
    assert!(
        out.contains("# [cfg (unix)] impl :: core :: convert :: From"),
        "{out}"
    );
}
