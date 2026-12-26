//! Pipe operator `|>`: left-to-right data pipelines without nested calls or temporary bindings
//! (problem 23).
//!
//! A token pass: `|>` (a joint `|` immediately followed by `>`) is never valid Rust, so valid
//! Rust passes through unchanged. `macro_rules!` definition bodies are skipped so custom macro
//! DSLs that define `|>` rules stay untouched.
//!
//! # Forms
//!
//! - `x |> f` → `f(x)` (works for paths, associated functions, enum constructors, and turbofish
//!   paths like `parse::<u32>`).
//! - `x |> f(a, b)` → `f(x, a, b)` (inserts `x` as the first argument when no `_` placeholder
//!   appears at top level).
//! - `x |> f(a, _, b)` → `f(a, x, b)` (substitutes the single top-level `_` placeholder).
//! - `x |> |v| v + 1` and `x |> (expr)` → `(|v| v + 1)(x)` and `(expr)(x)`.
//! - Trailing `?` and `.await` attach outside the rewritten call: `raw |> fetch(&c).await? |> parse?`
//!   → `parse(fetch(raw, &c).await?)?`.

use proc_macro2::{Delimiter, Group, Punct, Spacing, Span, TokenStream, TokenTree};
use quote::quote_spanned;

use crate::tokens::angle::matching_close;
use crate::tokens::params::argument_end;
use crate::tokens::punct::{is_joint, is_punct};
use crate::tokens::syntax::combine;

/// Keywords that start an enclosing statement or construct and cannot belong to the LHS of `|>`
/// unless a `{..}` block already closed that construct before `|>`.
const BLOCK_CONSTRUCTS: &[&str] = &["if", "while", "match", "for"];

/// Keywords that always stop a backward LHS scan.
const BOUNDARY_KEYWORDS: &[&str] = &[
    "let", "mut", "return", "break", "continue", "throw", "in", "else", "where", "yield", "do",
    "box", "pub", "fn", "struct", "enum", "trait", "impl", "type", "const", "static", "mod", "use",
];

pub(super) fn rewrite(tokens: TokenStream) -> syn::Result<TokenStream> {
    let mut errors: Option<syn::Error> = None;
    let out = walk(tokens, &mut errors);
    match errors {
        Some(err) => Err(err),
        None => Ok(out),
    }
}

fn walk(tokens: TokenStream, errors: &mut Option<syn::Error>) -> TokenStream {
    let mut seq: Vec<TokenTree> = tokens.into_iter().collect();
    // Recurse into child groups first, skipping `macro_rules! name { .. }` definition bodies.
    let mut idx = 0;
    while idx < seq.len() {
        if is_macro_rules_def(&seq, idx) {
            idx += 4;
            continue;
        }
        if let TokenTree::Group(group) = &seq[idx] {
            let mut rebuilt = Group::new(group.delimiter(), walk(group.stream(), errors));
            rebuilt.set_span(group.span());
            seq[idx] = TokenTree::Group(rebuilt);
        }
        idx += 1;
    }

    if !seq.windows(2).any(|w| is_pipe_pair(&w[0], &w[1])) {
        return seq.into_iter().collect();
    }

    rewrite_sequence(&seq, errors).into_iter().collect()
}

fn is_macro_rules_def(seq: &[TokenTree], at: usize) -> bool {
    matches!(seq.get(at), Some(TokenTree::Ident(w)) if w == "macro_rules")
        && seq.get(at + 1).is_some_and(|t| is_punct(t, '!'))
        && matches!(seq.get(at + 2), Some(TokenTree::Ident(_)))
        && matches!(seq.get(at + 3), Some(TokenTree::Group(_)))
}

fn is_pipe(seq: &[TokenTree], at: usize) -> bool {
    seq.get(at + 1)
        .is_some_and(|next| is_pipe_pair(&seq[at], next))
}

fn is_pipe_pair(first: &TokenTree, second: &TokenTree) -> bool {
    is_joint(first, '|') && is_punct(second, '>')
}

fn rewrite_sequence(seq: &[TokenTree], errors: &mut Option<syn::Error>) -> Vec<TokenTree> {
    let mut out: Vec<TokenTree> = Vec::with_capacity(seq.len());
    let mut i = 0;
    while i < seq.len() {
        if !is_pipe(seq, i) {
            out.push(seq[i].clone());
            i += 1;
            continue;
        }
        let span = seq[i].span();
        let start = lhs_start(&out);
        if start == out.len() {
            combine(
                errors,
                syn::Error::new(span, "expected an expression before `|>`"),
            );
            i += 2;
            continue;
        }
        let lhs: Vec<TokenTree> = out.drain(start..).collect();
        match parse_stage(seq, i + 2, span, &lhs) {
            Ok((next, rewritten)) => {
                out.extend(rewritten);
                i = next;
            }
            Err(err) => {
                combine(errors, err);
                out.extend(lhs);
                i += 2;
            }
        }
    }
    out
}

/// Finds where the LHS expression of `|>` begins at the tail of `out`.
fn lhs_start(out: &[TokenTree]) -> usize {
    let mut saw_brace = false;
    let mut i = out.len();
    while i > 0 {
        i -= 1;
        match &out[i] {
            TokenTree::Punct(p) => {
                let ch = p.as_char();
                if matches!(ch, ';' | ',') {
                    return i + 1;
                }
                if ch == '=' {
                    // `==`, `!=`, `<=`, `>=` stay inside the LHS; `=`, `+=`, `=>`, etc. end it.
                    let is_eq_cmp = (i > 0
                        && matches!(&out[i - 1], TokenTree::Punct(prev)
                            if prev.spacing() == Spacing::Joint
                                && matches!(prev.as_char(), '=' | '!' | '<' | '>')))
                        || (p.spacing() == Spacing::Joint
                            && out.get(i + 1).is_some_and(|n| is_punct(n, '=')));
                    if !is_eq_cmp {
                        return i + 1;
                    }
                }
                if ch == '>' && i > 0 && is_joint(&out[i - 1], '=') {
                    // `=>` match arm arrow.
                    return i + 1;
                }
                if ch == ':' {
                    let is_path_sep = (i > 0 && is_joint(&out[i - 1], ':'))
                        || (p.spacing() == Spacing::Joint
                            && out.get(i + 1).is_some_and(|n| is_punct(n, ':')));
                    if !is_path_sep {
                        return i + 1;
                    }
                }
            }
            TokenTree::Ident(word) => {
                let text = word.to_string();
                if BOUNDARY_KEYWORDS.contains(&text.as_str()) {
                    return i + 1;
                }
                if !saw_brace && BLOCK_CONSTRUCTS.contains(&text.as_str()) {
                    return i + 1;
                }
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                // A brace block followed directly by an expression-starting token (not `.`, `else`,
                // `as`, or a binary operator) ended the previous statement: e.g. `if c { a(); } x |> f`.
                if let Some(next) = out.get(i + 1)
                    && starts_new_statement_after_block(next)
                {
                    return i + 1;
                }
                saw_brace = true;
            }
            _ => {}
        }
    }
    0
}

fn starts_new_statement_after_block(next: &TokenTree) -> bool {
    match next {
        TokenTree::Ident(word) => !matches!(word.to_string().as_str(), "else" | "as"),
        TokenTree::Literal(_) => true,
        TokenTree::Group(g) => g.delimiter() == Delimiter::Brace,
        TokenTree::Punct(p) => p.as_char() == '#',
    }
}

/// Parses one stage after `|>` starting at `from`, returning `(next_index, rewritten_tokens)`.
fn parse_stage(
    seq: &[TokenTree],
    from: usize,
    pipe_span: Span,
    lhs: &[TokenTree],
) -> syn::Result<(usize, Vec<TokenTree>)> {
    if from >= seq.len() || ends_stage(seq, from) {
        return Err(syn::Error::new(
            pipe_span,
            "expected a function, closure, or call after `|>`",
        ));
    }

    // Case 1: Closure stage (`|v| ...`, `move |v| ...`, `async |v| ...`, `move[..] |v| ...`).
    if let Some(after_prefix) = closure_start(seq, from) {
        let end = closure_end(seq, after_prefix);
        let closure: TokenStream = seq[from..end].iter().cloned().collect();
        let lhs_stream: TokenStream = lhs.iter().cloned().collect();
        let (after_suffix, suffixes) = take_suffixes(seq, end);
        let suffix_stream: TokenStream = suffixes.iter().cloned().collect();
        let rewritten = quote_spanned!(pipe_span=> (#closure)(#lhs_stream) #suffix_stream);
        return Ok((after_suffix, rewritten.into_iter().collect()));
    }

    // Case 2: Parenthesized callable `(expr)`.
    if let TokenTree::Group(group) = &seq[from]
        && group.delimiter() == Delimiter::Parenthesis
    {
        let mut cursor = from + 1;
        let call = if let Some(TokenTree::Group(args)) = seq.get(cursor)
            && args.delimiter() == Delimiter::Parenthesis
        {
            cursor += 1;
            apply_call(&seq[from..=from], args, lhs, pipe_span)?
        } else {
            let callee = &seq[from];
            let lhs_stream: TokenStream = lhs.iter().cloned().collect();
            quote_spanned!(pipe_span=> (#callee)(#lhs_stream))
        };
        let (after_suffix, suffixes) = take_suffixes(seq, cursor);
        let suffix_stream: TokenStream = suffixes.iter().cloned().collect();
        return Ok((
            after_suffix,
            quote_spanned!(pipe_span=> #call #suffix_stream)
                .into_iter()
                .collect(),
        ));
    }

    // Case 3: Path / associated function / turbofish path, optionally followed by `(args)`.
    let Some(path_end) = parse_callable_path(seq, from) else {
        return Err(syn::Error::new(
            seq[from].span(),
            "expected a function, closure, or call after `|>`",
        ));
    };
    let callee = &seq[from..path_end];
    let mut cursor = path_end;
    let call = if let Some(TokenTree::Group(args)) = seq.get(cursor)
        && args.delimiter() == Delimiter::Parenthesis
    {
        cursor += 1;
        apply_call(callee, args, lhs, pipe_span)?
    } else {
        let callee_stream: TokenStream = callee.iter().cloned().collect();
        let lhs_stream: TokenStream = lhs.iter().cloned().collect();
        quote_spanned!(pipe_span=> #callee_stream(#lhs_stream))
    };
    let (after_suffix, suffixes) = take_suffixes(seq, cursor);
    let suffix_stream: TokenStream = suffixes.iter().cloned().collect();
    Ok((
        after_suffix,
        quote_spanned!(pipe_span=> #call #suffix_stream)
            .into_iter()
            .collect(),
    ))
}

/// Inserts `lhs` into `callee(args)`: replaces a single top-level `_` placeholder, or prepends
/// `lhs` as the first argument if no `_` placeholder is present.
fn apply_call(
    callee: &[TokenTree],
    args_group: &Group,
    lhs: &[TokenTree],
    pipe_span: Span,
) -> syn::Result<TokenStream> {
    let args: Vec<TokenTree> = args_group.stream().into_iter().collect();
    let mut slices: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    while start < args.len() {
        let end = argument_end(&args, start);
        if start < end {
            slices.push((start, end));
        }
        start = end + 1;
    }

    let placeholders: Vec<(usize, Span)> = slices
        .iter()
        .enumerate()
        .filter_map(|(idx, &(s, e))| {
            if e == s + 1
                && let TokenTree::Ident(id) = &args[s]
                && id == "_"
            {
                Some((idx, id.span()))
            } else {
                None
            }
        })
        .collect();

    if placeholders.len() > 1 {
        return Err(syn::Error::new(
            placeholders[1].1,
            "a pipe stage may use `_` at most once",
        ));
    }

    let mut rebuilt_args: Vec<TokenTree> = Vec::with_capacity(args.len() + lhs.len() + 2);
    let comma = || {
        let mut c = Punct::new(',', Spacing::Alone);
        c.set_span(pipe_span);
        TokenTree::Punct(c)
    };

    if let Some(&(target, _)) = placeholders.first() {
        for (idx, &(s, e)) in slices.iter().enumerate() {
            if idx > 0 {
                rebuilt_args.push(comma());
            }
            if idx == target {
                rebuilt_args.extend_from_slice(lhs);
            } else {
                rebuilt_args.extend_from_slice(&args[s..e]);
            }
        }
    } else {
        rebuilt_args.extend_from_slice(lhs);
        for &(s, e) in &slices {
            rebuilt_args.push(comma());
            rebuilt_args.extend_from_slice(&args[s..e]);
        }
    }

    let callee_stream: TokenStream = callee.iter().cloned().collect();
    let arg_stream: TokenStream = rebuilt_args.into_iter().collect();
    Ok(quote_spanned!(pipe_span=> #callee_stream(#arg_stream)))
}

/// Parses a path or turbofish path such as `parse`, `::core::mem::drop`, `Arc::new`,
/// `str::parse::<u32>`, or `self.transform`? No: only paths (identifiers separated by `::`, with
/// optional `::<..>` segments).
fn parse_callable_path(seq: &[TokenTree], from: usize) -> Option<usize> {
    let mut at = from;
    if is_joint_colon_pair(seq, at) {
        at += 2;
    }
    match seq.get(at)? {
        TokenTree::Ident(word) if !BOUNDARY_KEYWORDS.contains(&word.to_string().as_str()) => {
            at += 1;
        }
        _ => return None,
    }
    loop {
        if is_joint_colon_pair(seq, at) {
            if seq.get(at + 2).is_some_and(|t| is_punct(t, '<'))
                && let Some(close) = matching_close(seq, at + 2)
            {
                at = close + 1;
                continue;
            }
            if matches!(seq.get(at + 2), Some(TokenTree::Ident(_))) {
                at += 3;
                continue;
            }
        }
        break;
    }
    Some(at)
}

fn is_joint_colon_pair(seq: &[TokenTree], at: usize) -> bool {
    seq.get(at).is_some_and(|t| is_joint(t, ':'))
        && seq.get(at + 1).is_some_and(|t| is_punct(t, ':'))
}

/// If a closure begins at `from`, returns the index of the opening `|` (or `||`).
fn closure_start(seq: &[TokenTree], from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        match seq.get(at) {
            Some(TokenTree::Ident(w)) if w == "async" || w == "static" => at += 1,
            Some(TokenTree::Ident(w)) if w == "move" => {
                at += 1;
                if matches!(seq.get(at), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Bracket)
                {
                    at += 1;
                }
            }
            _ => break,
        }
    }
    seq.get(at)
        .is_some_and(|t| is_punct(t, '|') && !is_pipe(seq, at))
        .then_some(at)
}

/// Finds the end of a closure whose parameter list opens at `pipe_open`.
fn closure_end(seq: &[TokenTree], pipe_open: usize) -> usize {
    let after_params = if is_joint(&seq[pipe_open], '|')
        && seq.get(pipe_open + 1).is_some_and(|t| is_punct(t, '|'))
    {
        pipe_open + 2
    } else {
        seq[pipe_open + 1..]
            .iter()
            .position(|t| is_punct(t, '|'))
            .map_or(seq.len(), |off| pipe_open + 1 + off + 1)
    };
    let mut at = after_params;
    // Optional `-> ReturnType { body }`
    if seq.get(at).is_some_and(|t| is_joint(t, '-'))
        && seq.get(at + 1).is_some_and(|t| is_punct(t, '>'))
    {
        at += 2;
        while at < seq.len() {
            if matches!(&seq[at], TokenTree::Group(g) if g.delimiter() == Delimiter::Brace) {
                return at + 1;
            }
            at += 1;
        }
        return seq.len();
    }
    // Block-bodied closure `|x| { ... }` ends at the block.
    if matches!(seq.get(at), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace) {
        return at + 1;
    }
    // Expression-bodied closure `|x| x + 1` ends at the next `|>`, `,`, `;`, `=>`, or a
    // top-level `{..}` block (such as an `if`/`match` body) unless it is a struct literal.
    let body_start = at;
    while at < seq.len() && !ends_stage(seq, at) {
        if let TokenTree::Group(g) = &seq[at]
            && g.delimiter() == Delimiter::Brace
            && !brace_belongs_to_closure_expr(seq, body_start, at)
        {
            break;
        }
        at += 1;
    }
    at
}

fn brace_belongs_to_closure_expr(seq: &[TokenTree], body_start: usize, at: usize) -> bool {
    if at == body_start {
        return true;
    }
    // Struct literal like `S { a: 1 }` or `mod::S { a: 1 }` or `Self { .. }`.
    if let TokenTree::Ident(word) = &seq[at - 1]
        && word
            .to_string()
            .chars()
            .next()
            .is_some_and(char::is_uppercase)
    {
        return true;
    }
    // Control-flow expression inside the closure body (`|v| if v > 0 { 1 } else { 0 }`).
    matches!(
        &seq[body_start],
        TokenTree::Ident(w)
            if matches!(
                w.to_string().as_str(),
                "if" | "match" | "loop" | "while" | "for" | "unsafe" | "async" | "const"
            )
    )
}

fn ends_stage(seq: &[TokenTree], at: usize) -> bool {
    is_pipe(seq, at)
        || is_punct(&seq[at], ';')
        || is_punct(&seq[at], ',')
        || (is_joint(&seq[at], '=') && seq.get(at + 1).is_some_and(|n| is_punct(n, '>')))
}

/// Consumes any trailing `?` and `.await` suffixes right after a stage.
fn take_suffixes(seq: &[TokenTree], mut at: usize) -> (usize, Vec<TokenTree>) {
    let mut out = Vec::new();
    loop {
        if seq.get(at).is_some_and(|t| is_punct(t, '?')) {
            out.push(seq[at].clone());
            at += 1;
        } else if seq.get(at).is_some_and(|t| is_punct(t, '.'))
            && matches!(seq.get(at + 1), Some(TokenTree::Ident(w)) if w == "await")
        {
            out.push(seq[at].clone());
            out.push(seq[at + 1].clone());
            at += 2;
        } else {
            break;
        }
    }
    (at, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact(tokens: &TokenStream) -> String {
        tokens.to_string().split_whitespace().collect()
    }

    fn expand(source: &str) -> String {
        rewrite(source.parse().unwrap()).map_or_else(|err| err.to_string(), |out| compact(&out))
    }

    fn same(source: &str) -> String {
        compact(&source.parse().unwrap())
    }

    #[test]
    fn chained_pipes_lower_left_to_right_with_placeholders_and_suffixes() {
        assert_eq!(
            expand("let r = raw |> parse? |> validate(_, &cfg)? |> clamp(0, _, 10) |> Arc::new;"),
            same("let r = Arc::new(clamp(0, validate(parse(raw)?, &cfg)?, 10));")
        );
    }

    #[test]
    fn implicit_first_arg_and_await_suffixes_work() {
        assert_eq!(
            expand("let r = url |> fetch(&client).await? |> decode;"),
            same("let r = decode(fetch(url, &client).await?);")
        );
    }

    #[test]
    fn closures_and_control_flow_boundaries_are_respected() {
        assert_eq!(
            expand("if x + 1 |> |v| v * 2 |> is_even { a(); } y |> wrap"),
            same("if is_even((|v| v * 2)(x + 1)) { a(); } wrap(y)")
        );
        assert_eq!(
            expand("match raw |> trim { \"\" => 0, s => s |> len }"),
            same("match trim(raw) { \"\" => 0, s => len(s) }")
        );
    }

    #[test]
    fn valid_rust_and_macro_rules_pass_through_unchanged() {
        let valid = r"
            macro_rules! dsl { ($a:expr |> $b:expr) => { ($a, $b) }; }
            fn f(a: u8, b: u8) -> u8 { let c = |x: u8| x | b; c(a) }
        ";
        assert_eq!(expand(valid), same(valid));
    }

    #[test]
    fn misuse_reports_clear_errors() {
        assert!(expand("|> f").contains("expected an expression before `|>`"));
        assert!(expand("x |>;").contains("expected a function, closure, or call after `|>`"));
        assert!(expand("x |> f(_, _)").contains("at most once"));
        assert!(expand("x |> 42").contains("expected a function, closure, or call after `|>`"));
    }
}
