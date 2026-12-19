//! String interpolation with arbitrary expressions: `$"hello {user.name}, total = {a + b:.2}"`
//! → `::std::format!("hello {}, total = {:.2}", user.name, a + b)` (problem 22).
//!
//! A token pass: `$` followed by a string literal is never valid Rust (even in `macro_rules!`,
//! `$` only introduces identifiers, `crate`, or repetition groups), so valid Rust passes through
//! unchanged. It runs early in `TOKEN_PASSES` so expression sugar inside `{..}` (such as
//! `.parse<u32>()`, `|>`, or named arguments) is lowered by the passes that follow.
//!
//! # Rules
//!
//! - `$"..."` and raw forms `$r"..."`, `$r#"..."#` expand to `::std::format!(..)`.
//! - `{{` and `}}` stay escaped braces in the format string.
//! - `{expr}` and `{expr:format_spec}` extract `expr` as a positional argument and keep the
//!   optional `:format_spec` in the format string.
//! - A top-level single `:` (outside nested groups, strings, chars, and `::`) begins the format
//!   specifier, so `{std::u8::MAX:04x}` and `{S { a: 1 }:?}` both split cleanly.
//! - Spans of extracted expression tokens are mapped onto the string literal so compiler errors
//!   point back at the user's interpolated string.

use proc_macro2::{Group, Literal, Span, TokenStream, TokenTree};
use quote::quote_spanned;
use syn::LitStr;

use crate::tokens::angle::angle_depth;
use crate::tokens::map_sequences_reporting;
use crate::tokens::punct::is_punct;
use crate::tokens::syntax::combine;

pub(super) fn rewrite(tokens: TokenStream) -> syn::Result<TokenStream> {
    map_sequences_reporting(tokens, rewrite_sequence)
}

fn rewrite_sequence(seq: &[TokenTree], errors: &mut Option<syn::Error>) -> Vec<TokenTree> {
    let mut out = Vec::with_capacity(seq.len());
    let mut i = 0;
    while i < seq.len() {
        if is_punct(&seq[i], '$')
            && let Some(TokenTree::Literal(lit)) = seq.get(i + 1)
            && let Ok(str_lit) = syn::parse2::<LitStr>(TokenTree::Literal(lit.clone()).into())
        {
            match expand(seq[i].span(), &str_lit) {
                Ok(tokens) => {
                    out.extend(tokens);
                    i += 2;
                    continue;
                }
                Err(err) => {
                    combine(errors, err);
                    i += 2;
                    continue;
                }
            }
        }
        out.push(seq[i].clone());
        i += 1;
    }
    out
}

fn expand(dollar: Span, lit: &LitStr) -> syn::Result<TokenStream> {
    let raw = lit.value();
    let lit_span = lit.span();
    let mut fmt_out = String::with_capacity(raw.len());
    let mut args: Vec<TokenStream> = Vec::new();

    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                if bytes.get(i + 1) == Some(&b'{') {
                    fmt_out.push_str("{{");
                    i += 2;
                    continue;
                }
                let (expr_src, spec_src, next) = parse_hole(&raw, i + 1, lit_span)?;
                let trimmed = expr_src.trim();
                if trimmed.is_empty() {
                    return Err(syn::Error::new(
                        lit_span,
                        "expected an expression inside `{..}` in interpolated string",
                    ));
                }
                let expr_tokens: TokenStream = trimmed.parse().map_err(|err| {
                    syn::Error::new(
                        lit_span,
                        format!("invalid expression `{trimmed}` in interpolated string: {err}"),
                    )
                })?;
                if has_top_level_comma(&expr_tokens) {
                    return Err(syn::Error::new(
                        lit_span,
                        "expected a single expression inside `{..}` in interpolated string",
                    ));
                }
                args.push(respan(expr_tokens, lit_span));
                fmt_out.push('{');
                if let Some(spec) = spec_src {
                    fmt_out.push(':');
                    fmt_out.push_str(spec);
                }
                fmt_out.push('}');
                i = next;
            }
            b'}' => {
                if bytes.get(i + 1) == Some(&b'}') {
                    fmt_out.push_str("}}");
                    i += 2;
                    continue;
                }
                return Err(syn::Error::new(
                    lit_span,
                    "unmatched `}` in interpolated string; write `}}` for a literal `}`",
                ));
            }
            _ => {
                let ch = raw[i..].chars().next().unwrap_or_default();
                fmt_out.push(ch);
                i += ch.len_utf8();
            }
        }
    }

    let mut fmt_lit = Literal::string(&fmt_out);
    fmt_lit.set_span(lit_span);
    Ok(quote_spanned! {dollar=>
        ::std::format!(#fmt_lit #(, #args)*)
    })
}

/// Scans the contents of one `{expr}` or `{expr:spec}` starting right after `{`.
/// Returns `(expr_slice, optional_spec_slice, index_after_closing_brace)`.
fn parse_hole(src: &str, start: usize, span: Span) -> syn::Result<(&str, Option<&str>, usize)> {
    let bytes = src.as_bytes();
    let mut i = start;
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut colon_pos: Option<usize> = None;

    while i < bytes.len() {
        if let Some(colon) = colon_pos {
            // Inside the format specifier: a fill character like `}` may precede `<`, `^`, or `>`.
            if i == colon + 1
                && let Some(fill) = src[i..].chars().next()
            {
                let after = i + fill.len_utf8();
                if matches!(bytes.get(after), Some(b'<' | b'^' | b'>')) {
                    i = after + 1;
                    continue;
                }
            }
            if bytes[i] == b'}' {
                return Ok((&src[start..colon], Some(&src[colon + 1..i]), i + 1));
            }
            let ch = src[i..].chars().next().unwrap_or_default();
            i += ch.len_utf8();
            continue;
        }

        match bytes[i] {
            // Raw string literal: r"..." or r#"..."#
            b'r' if matches!(bytes.get(i + 1), Some(b'"' | b'#')) => {
                if let Some(after) = skip_raw_string(bytes, i) {
                    i = after;
                    continue;
                }
                i += 1;
            }
            // Normal string literal
            b'"' => {
                i = skip_quoted(bytes, i, b'"', span)?;
            }
            // Char literal vs lifetime ('a vs 'a' / '\'' / '}')
            b'\'' => {
                if let Some(after) = skip_char_literal(src, i) {
                    i = after;
                } else {
                    i += 1;
                }
            }
            b'{' => {
                brace_depth += 1;
                i += 1;
            }
            b'}' => {
                if brace_depth == 0 && paren_depth == 0 && bracket_depth == 0 {
                    return Ok((&src[start..i], None, i + 1));
                }
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
            }
            b'(' => {
                paren_depth += 1;
                i += 1;
            }
            b')' => {
                paren_depth = paren_depth.saturating_sub(1);
                i += 1;
            }
            b'[' => {
                bracket_depth += 1;
                i += 1;
            }
            b']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                i += 1;
            }
            b':' if brace_depth == 0 && paren_depth == 0 && bracket_depth == 0 => {
                if bytes.get(i + 1) == Some(&b':') {
                    // Path separator `::` is part of the expression, not a format specifier.
                    i += 2;
                } else {
                    colon_pos = Some(i);
                    i += 1;
                }
            }
            _ => {
                let ch = src[i..].chars().next().unwrap_or_default();
                i += ch.len_utf8();
            }
        }
    }

    Err(syn::Error::new(
        span,
        "unclosed `{` in interpolated string; write `{{` for a literal `{`",
    ))
}

fn skip_quoted(bytes: &[u8], start: usize, quote: u8, span: Span) -> syn::Result<usize> {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return Ok(i + 1);
        }
        i += 1;
    }
    Err(syn::Error::new(
        span,
        "unterminated string literal inside interpolated expression",
    ))
}

fn skip_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut hashes = 0usize;
    let mut i = start + 1;
    while bytes.get(i) == Some(&b'#') {
        hashes += 1;
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut matched = 0;
            while matched < hashes && bytes.get(i + 1 + matched) == Some(&b'#') {
                matched += 1;
            }
            if matched == hashes {
                return Some(i + 1 + hashes);
            }
        }
        i += 1;
    }
    None
}

/// Skips a character literal (`'a'`, `'}'`, `'\''`, `'\u{7f}'`) while leaving lifetimes (`'a`) alone.
fn skip_char_literal(src: &str, start: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let next = *bytes.get(start + 1)?;
    if next == b'\\' {
        let mut i = start + 2;
        if i < bytes.len() {
            // Advance past the escaped character so `'\''` does not stop early.
            i += 1;
        }
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                return Some(i + 1);
            }
            i += 1;
        }
        return None;
    }
    let ch = src[start + 1..].chars().next()?;
    let after = start + 1 + ch.len_utf8();
    (bytes.get(after) == Some(&b'\'')).then_some(after + 1)
}

fn has_top_level_comma(tokens: &TokenStream) -> bool {
    let seq: Vec<TokenTree> = tokens.clone().into_iter().collect();
    let mut depth = 0usize;
    for at in 0..seq.len() {
        if depth == 0 && is_punct(&seq[at], ',') {
            return true;
        }
        depth = angle_depth(&seq, at, depth);
    }
    false
}

fn respan(tokens: TokenStream, span: Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(group) => {
                let mut rebuilt = Group::new(group.delimiter(), respan(group.stream(), span));
                rebuilt.set_span(span);
                TokenTree::Group(rebuilt)
            }
            mut other => {
                other.set_span(span);
                other
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact(tokens: &TokenStream) -> String {
        tokens.to_string().split_whitespace().collect()
    }

    fn expand_str(source: &str) -> String {
        rewrite(source.parse().unwrap()).map_or_else(|err| err.to_string(), |out| compact(&out))
    }

    fn same(source: &str) -> String {
        compact(&source.parse().unwrap())
    }

    #[test]
    fn expressions_and_format_specs_lower_to_std_format() {
        assert_eq!(
            expand_str(r#"let s = $"hello {user.name}, total = {a + b:.2}";"#),
            same(r#"let s = ::std::format!("hello {}, total = {:.2}", user.name, a + b);"#)
        );
    }

    #[test]
    fn escaped_braces_paths_struct_literals_and_nested_strings_work() {
        assert_eq!(
            expand_str(r##"let s = $r#"{{ok}} {u8::MAX:04x} {S { a: 1 }:?} {m.get("a:b"):?}"#;"##),
            same(
                r#"let s = ::std::format!("{{ok}} {:04x} {:?} {:?}", u8::MAX, S { a: 1 }, m.get("a:b"));"#
            )
        );
    }

    #[test]
    fn char_literals_and_fill_braces_do_not_close_interpolation_early() {
        assert_eq!(
            expand_str(r#"let s = $"{'}':?} {n:}>4}";"#),
            same(r#"let s = ::std::format!("{:?} {:}>4}", '}', n);"#)
        );
    }

    #[test]
    fn plain_dollar_in_macro_rules_and_ordinary_strings_stay_unchanged() {
        let valid = r#"
            macro_rules! m { ($x:expr) => { format!("hi {x}") }; }
            let a = "not {interpolated}";
            let b = b"bytes";
        "#;
        assert_eq!(expand_str(valid), same(valid));
    }

    #[test]
    fn malformed_interpolations_report_clear_errors() {
        assert!(expand_str(r#"let _ = $"hi {a";"#).contains("unclosed `{`"));
        assert!(expand_str(r#"let _ = $"hi }";"#).contains("unmatched `}`"));
        assert!(expand_str(r#"let _ = $"hi {}";"#).contains("expected an expression"));
        assert!(expand_str(r#"let _ = $"hi {a, b}";"#).contains("expected a single expression"));
    }
}
