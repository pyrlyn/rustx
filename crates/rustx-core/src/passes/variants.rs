//! `#[variants]` / `#[variants(as_mut, into)]`: enum variant predicates and extractors
//! (problem 24).
//!
//! An AST pass (valid Rust syntax, so it works in `sugar!`, under `#[sugared]`, and as the
//! standalone `#[rustx::variants]` attribute macro):
//!
//! - Every variant gets `is_<snake>(&self) -> bool`.
//! - Every payload variant (tuple or struct fields) gets `as_<snake>(&self) -> Option<...>`:
//!   one field yields `Option<&T>`, multiple fields yield `Option<(&T1, &T2, ...)>`.
//! - `as_mut` adds `as_<snake>_mut(&mut self) -> Option<...>` with `&mut` references.
//! - `into` adds `into_<snake>(self) -> Option<...>` returning owned values.
//! - `all` enables both `as_mut` and `into`.

use std::collections::HashMap;

use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, format_ident, quote_spanned};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Attribute, Fields, Item, ItemEnum};

use super::attr_flags::parse_flags;
use super::item_lists::{Entry, ExpandList, for_each_list, insert_after};
use crate::tokens::syntax::{combine, conditional_attributes, introduced_span, take_attr};

/// Name of the attribute this pass reads and removes.
const ATTR: &str = "variants";

const USAGE: &str = "#[variants(as_mut, into, all)]";

#[derive(Default)]
struct Flags {
    as_mut: bool,
    into: bool,
}

pub(in crate::passes) fn lower(file: &mut syn::File) -> syn::Result<()> {
    let mut pass = Lower { errors: None };
    for_each_list(file, &mut pass);
    pass.errors.map_or(Ok(()), Err)
}

struct Lower {
    errors: Option<syn::Error>,
}

impl ExpandList for Lower {
    fn expand_list<T: Entry>(&mut self, list: &mut Vec<T>) {
        insert_after(list, |item| match expand(item) {
            Ok(added) => added,
            Err(err) => {
                combine(&mut self.errors, err);
                Vec::new()
            }
        });
    }
}

fn expand(item: &mut Item) -> syn::Result<Vec<Item>> {
    let (attrs, kind) = match item {
        Item::Enum(item) => return expand_enum(item),
        Item::Struct(item) => (&mut item.attrs, "a struct"),
        Item::Union(item) => (&mut item.attrs, "a union"),
        _ => return Ok(Vec::new()),
    };
    let mut errors = None;
    while let Some(attr) = take_attr(attrs, ATTR) {
        combine(
            &mut errors,
            syn::Error::new(
                attr.path().span(),
                format!("`#[variants]` goes on an enum, not {kind}"),
            ),
        );
    }
    errors.map_or_else(|| Ok(Vec::new()), Err)
}

fn expand_enum(item: &mut ItemEnum) -> syn::Result<Vec<Item>> {
    let Some(attr) = take_attr(&mut item.attrs, ATTR) else {
        return Ok(Vec::new());
    };
    let span = attr.path().span();
    let mut errors = None;
    while let Some(again) = take_attr(&mut item.attrs, ATTR) {
        combine(
            &mut errors,
            syn::Error::new(again.path().span(), "`#[variants]` is given twice"),
        );
    }
    let flags = match parse_variant_flags(&attr) {
        Ok(flags) => flags,
        Err(err) => {
            combine(&mut errors, err);
            Flags::default()
        }
    };

    let mut seen: HashMap<String, Ident> = HashMap::new();
    let mut methods = Vec::new();
    for variant in &item.variants {
        let snake = to_snake_case(&variant.ident.unraw().to_string());
        if let Some(first) = seen.get(&snake) {
            combine(
                &mut errors,
                syn::Error::new(
                    variant.ident.span(),
                    format!(
                        "variant `{}` maps to `{snake}`, colliding with `{first}`",
                        variant.ident
                    ),
                ),
            );
            continue;
        }
        seen.insert(snake.clone(), variant.ident.clone());
        methods.extend(variant_methods(variant, &item.vis, &snake, &flags));
    }

    if let Some(err) = errors {
        return Err(err);
    }

    let ident = &item.ident;
    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
    let generated: Item = syn::parse2(quote_spanned! {span=>
        #[allow(dead_code)]
        impl #impl_generics #ident #ty_generics #where_clause {
            #(#methods)*
        }
    })?;
    Ok(vec![generated])
}

fn parse_variant_flags(attr: &Attribute) -> syn::Result<Flags> {
    let mut flags = Flags::default();
    parse_flags(attr, USAGE, |meta| {
        let name = meta.path.to_token_stream().to_string();
        match name.as_str() {
            "as_mut" => flags.as_mut = true,
            "into" => flags.into = true,
            "all" => {
                flags.as_mut = true;
                flags.into = true;
            }
            _ => {
                return Err(meta.error(format!(
                    "unknown `#[variants]` flag `{name}`; expected `as_mut`, `into`, or `all`"
                )));
            }
        }
        Ok(false)
    })?;
    Ok(flags)
}

fn variant_methods(
    variant: &syn::Variant,
    vis: &syn::Visibility,
    snake: &str,
    flags: &Flags,
) -> Vec<TokenStream> {
    let span = variant.ident.span();
    let name = &variant.ident;
    let cfgs = conditional_attributes(&variant.attrs);
    let mut methods = Vec::new();

    // `is_<snake>(&self) -> bool`
    let is_fn = format_ident!("is_{snake}", span = span);
    let wild_pat = match &variant.fields {
        Fields::Unit => quote_spanned!(span=> Self::#name),
        Fields::Unnamed(_) => quote_spanned!(span=> Self::#name(..)),
        Fields::Named(_) => quote_spanned!(span=> Self::#name { .. }),
    };
    methods.push(quote_spanned! {span=>
        #(#cfgs)*
        #[inline]
        #vis fn #is_fn(&self) -> bool {
            ::core::matches!(self, #wild_pat)
        }
    });

    let fields: Vec<&syn::Field> = match &variant.fields {
        Fields::Unit => return methods,
        Fields::Unnamed(u) => u.unnamed.iter().collect(),
        Fields::Named(n) => n.named.iter().collect(),
    };
    if fields.is_empty() {
        return methods;
    }

    let bindings: Vec<Ident> = (0..fields.len())
        .map(|k| Ident::new(&format!("__rustx_v{k}"), introduced_span(span)))
        .collect();
    let destructure = match &variant.fields {
        Fields::Unnamed(_) => quote_spanned!(span=> Self::#name(#(#bindings),*)),
        Fields::Named(n) => {
            let pairs = n.named.iter().zip(&bindings).map(|(f, b)| {
                let fid = &f.ident;
                quote_spanned!(span=> #fid: #b)
            });
            quote_spanned!(span=> Self::#name { #(#pairs),* })
        }
        Fields::Unit => unreachable!(),
    };
    let ret_val = if bindings.len() == 1 {
        let only = &bindings[0];
        quote_spanned!(span=> #only)
    } else {
        quote_spanned!(span=> (#(#bindings),*))
    };

    // `as_<snake>(&self) -> Option<...>`
    let as_fn = format_ident!("as_{snake}", span = span);
    let ref_ty = payload_type(&fields, Mode::Ref, span);
    methods.push(quote_spanned! {span=>
        #(#cfgs)*
        #[inline]
        #vis fn #as_fn(&self) -> ::core::option::Option<#ref_ty> {
            match self {
                #destructure => ::core::option::Option::Some(#ret_val),
                _ => ::core::option::Option::None,
            }
        }
    });

    if flags.as_mut {
        let as_mut_fn = format_ident!("as_{snake}_mut", span = span);
        let mut_ty = payload_type(&fields, Mode::Mut, span);
        methods.push(quote_spanned! {span=>
            #(#cfgs)*
            #[inline]
            #vis fn #as_mut_fn(&mut self) -> ::core::option::Option<#mut_ty> {
                match self {
                    #destructure => ::core::option::Option::Some(#ret_val),
                    _ => ::core::option::Option::None,
                }
            }
        });
    }

    if flags.into {
        let into_fn = format_ident!("into_{snake}", span = span);
        let owned_ty = payload_type(&fields, Mode::Owned, span);
        methods.push(quote_spanned! {span=>
            #(#cfgs)*
            #[inline]
            #vis fn #into_fn(self) -> ::core::option::Option<#owned_ty> {
                match self {
                    #destructure => ::core::option::Option::Some(#ret_val),
                    _ => ::core::option::Option::None,
                }
            }
        });
    }

    methods
}

#[derive(Clone, Copy)]
enum Mode {
    Ref,
    Mut,
    Owned,
}

fn payload_type(fields: &[&syn::Field], mode: Mode, span: Span) -> TokenStream {
    let wrap = |ty: &syn::Type| match mode {
        Mode::Ref => quote_spanned!(span=> &#ty),
        Mode::Mut => quote_spanned!(span=> &mut #ty),
        Mode::Owned => quote_spanned!(span=> #ty),
    };
    if fields.len() == 1 {
        wrap(&fields[0].ty)
    } else {
        let elems = fields.iter().map(|f| wrap(&f.ty));
        quote_spanned!(span=> (#(#elems),*))
    }
}

/// Converts `PascalCase` (including acronyms such as `IOError` or `Http2Url`) to `snake_case`.
fn to_snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &ch) in chars.iter().enumerate() {
        if ch.is_uppercase() {
            let prev_lower_or_digit =
                i > 0 && (chars[i - 1].is_lowercase() || chars[i - 1].is_ascii_digit());
            let prev_upper_next_lower = i > 0
                && chars[i - 1].is_uppercase()
                && chars.get(i + 1).is_some_and(|next| next.is_lowercase());
            if (prev_lower_or_digit || prev_upper_next_lower) && !out.ends_with('_') {
                out.push('_');
            }
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    fn lowered(input: TokenStream) -> syn::Result<String> {
        let mut file: syn::File = syn::parse2(input)?;
        lower(&mut file)?;
        Ok(file.into_token_stream().to_string())
    }

    fn errors(input: TokenStream) -> Vec<String> {
        lowered(input)
            .err()
            .into_iter()
            .flatten()
            .map(|err| err.to_string())
            .collect()
    }

    #[test]
    fn pascal_case_and_acronyms_convert_to_snake_case() {
        assert_eq!(to_snake_case("Click"), "click");
        assert_eq!(to_snake_case("KeyPress"), "key_press");
        assert_eq!(to_snake_case("IOError"), "io_error");
        assert_eq!(to_snake_case("Http2Url"), "http2_url");
    }

    #[test]
    fn generates_predicates_and_extractors_for_all_variant_shapes() {
        let out = lowered(quote! {
            #[variants(all)]
            pub enum Event {
                Click { x: u32, y: u32 },
                Key(char),
                Quit,
            }
        })
        .unwrap();
        assert!(out.contains("pub fn is_click"), "{out}");
        assert!(out.contains("pub fn as_click"), "{out}");
        assert!(out.contains("pub fn as_click_mut"), "{out}");
        assert!(out.contains("pub fn into_click"), "{out}");
        assert!(out.contains("pub fn is_key"), "{out}");
        assert!(
            out.contains("pub fn as_key (& self) -> :: core :: option :: Option < & char >"),
            "{out}"
        );
        assert!(out.contains("pub fn is_quit"), "{out}");
        assert!(!out.contains("as_quit"), "{out}");
    }

    #[test]
    fn preserves_variant_and_enum_cfg_attributes() {
        let out = lowered(quote! {
            #[cfg(unix)]
            #[variants]
            pub enum Signal {
                #[cfg(target_os = "macos")]
                Mach(u32),
                Term,
            }
        })
        .unwrap();
        assert!(
            out.contains("# [cfg (unix)] # [allow (dead_code)] impl Signal"),
            "{out}"
        );
        assert!(
            out.contains("# [cfg (target_os = \"macos\")] # [inline] pub fn is_mach"),
            "{out}"
        );
    }

    #[test]
    fn reports_misuse_on_non_enums_bad_flags_and_collisions() {
        assert_eq!(
            errors(quote! { #[variants] struct S; }),
            ["`#[variants]` goes on an enum, not a struct"]
        );
        assert_eq!(
            errors(quote! { #[variants] #[variants] enum E { A } }),
            ["`#[variants]` is given twice"]
        );
        assert!(
            errors(quote! { #[variants(bogus)] enum E { A } })[0]
                .contains("unknown `#[variants]` flag `bogus`")
        );
        assert!(
            errors(quote! { #[variants] enum E { FooBar, Foo_Bar } })[0]
                .contains("colliding with `FooBar`")
        );
    }
}
