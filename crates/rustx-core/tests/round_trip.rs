//! Round trips over every expansion (T19.21): each snapshot case and each Rust example of the
//! guide is expanded, converted back with `rustx_core::sugar`, and expanded again. The second
//! expansion must have the tokens of the first.
//!
//! The lists below say how much of the sugar comes back. Both directions are checked, so a new
//! reverse rule or a new case shows up here as a line to move.

// The helpers of a test may panic like the test itself; the clippy settings cover only the latter.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use rustx_core::{MacroTokens, without_trailing_commas};
use syn::visit::Visit;

/// The conversion gives back the sugar as it was written.
const FULL: &[&str] = &[
    "bound_presets",
    "capture_lists",
    "prefix_types_iter",
    "string_literals",
    "var",
    "bound-presets.md block 1",
    "boxed-traits.md block 1",
    "capture-lists.md block 1",
    "cli.md block 1",
    "data.md block 1",
    "delegate.md block 1",
    "field-defaults.md block 1",
    "fmt.md block 1",
    "fmt.md block 2",
    "into-params.md block 1",
    "migrate.md block 2",
    "migrate.md block 4",
    "migrate.md block 8",
    "migrate.md block 10",
    "migrate.md block 12",
    "migrate.md block 14",
    "migrate.md block 16",
    "migrate.md block 18",
    "migrate.md block 22",
    "migrate.md block 24",
    "migrate.md block 26",
    "migrate.md block 28",
    "migrate.md block 30",
    "migrate.md block 32",
    "newtype.md block 1",
    "param-defaults.md block 1",
    "rc.md block 3",
    "var.md block 1",
];

/// No rule matches the expansion, so it comes back byte for byte.
const UNCHANGED: &[&str] = &[
    "derive_presets",
    "string_interp",
    "variants",
    "borrows.md block 1",
    "cli.md block 3 sugar 1",
    "cli.md block 3 sugar 2",
    "derive-presets.md block 1",
    "dyn-traits.md block 1",
    "from-lifetimes.md block 1",
    "inline-bounds.md block 1",
    // rustfmt's comma after the `where` list keeps a generic from becoming an inline bound.
    "migrate.md block 20",
    "string-interpolation.md block 1",
    "widen.md block 1",
];

/// Cases that show an error, so there is no expansion to convert.
const NOT_EXPANDED: &[&str] = &[
    "inline_bounds_known_type",
    "prefix_types_tilde_without_trait",
];

/// Code of a case or of an example, named after its file and place.
struct Source {
    name: String,
    tokens: TokenStream,
    /// Whether the code is a `sugar!` body. Plain Rust is only checked for its meaning.
    is_sugar: bool,
}

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn files(dir: &str, extension: &str) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(manifest_dir().join(dir))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no .{extension} files in {dir}");
    paths
}

fn cases() -> Vec<Source> {
    files("tests/cases", "rustx")
        .iter()
        .map(|path| Source {
            name: path.file_stem().unwrap().to_string_lossy().into_owned(),
            tokens: std::fs::read_to_string(path).unwrap().parse().unwrap(),
            is_sugar: true,
        })
        .collect()
}

/// The Rust code blocks of a Markdown page, in order.
fn rust_blocks(page: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<(bool, String)> = None;
    for line in page.lines() {
        match (&mut open, line.strip_prefix("```")) {
            (None, Some(language)) => open = Some((language.starts_with("rust"), String::new())),
            (Some(_), Some(_)) => {
                if let Some((true, body)) = open.take() {
                    blocks.push(body);
                }
            }
            (Some((_, body)), None) => {
                body.push_str(line);
                body.push('\n');
            }
            (None, None) => {}
        }
    }
    blocks
}

/// The bodies of the `sugar!` calls of a file.
struct SugarBodies(Vec<TokenStream>);

impl<'ast> Visit<'ast> for SugarBodies {
    fn visit_macro(&mut self, call: &'ast syn::Macro) {
        if call
            .path
            .segments
            .last()
            .is_some_and(|s| s.ident == "sugar")
        {
            self.0.push(call.tokens.clone());
        }
    }
}

/// An example is a file, or statements as a doc test takes them.
fn parse_example(name: &str, code: &str) -> syn::File {
    syn::parse_str(code)
        .or_else(|_| syn::parse_str(&format!("fn main() {{\n{code}\n}}")))
        .unwrap_or_else(|err| panic!("{name}: {err}"))
}

fn guide_examples() -> Vec<Source> {
    let mut sources = Vec::new();
    for path in files("../../docs/guide", "md") {
        let page = std::fs::read_to_string(&path).unwrap();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        for (index, code) in rust_blocks(&page).iter().enumerate() {
            let name = format!("{file} block {}", index + 1);
            let example = parse_example(&name, code);
            let mut bodies = SugarBodies(Vec::new());
            bodies.visit_file(&example);
            if bodies.0.is_empty() {
                sources.push(Source {
                    name,
                    tokens: example.into_token_stream(),
                    is_sugar: false,
                });
                continue;
            }
            let several = bodies.0.len() > 1;
            for (at, tokens) in bodies.0.into_iter().enumerate() {
                sources.push(Source {
                    name: if several {
                        format!("{name} sugar {}", at + 1)
                    } else {
                        name.clone()
                    },
                    tokens,
                    is_sugar: true,
                });
            }
        }
    }
    sources
}

/// The tokens one by one, so the spacing between them does not count.
fn leaves(tokens: TokenStream, out: &mut Vec<String>) {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                out.push(open.to_owned());
                leaves(group.stream(), out);
                out.push(close.to_owned());
            }
            TokenTree::Punct(punct) => out.push(punct.as_char().to_string()),
            other => out.push(other.to_string()),
        }
    }
}

/// Tokens to compare: without the commas rustfmt adds, and with std items named by their last
/// segment, because the passes write full paths where the source may use a short name.
fn comparable(tokens: TokenStream) -> Vec<String> {
    let mut all = Vec::new();
    leaves(without_trailing_commas(tokens, MacroTokens::Kept), &mut all);
    let mut out: Vec<String> = Vec::with_capacity(all.len());
    let mut at = 0;
    while at < all.len() {
        if let Some(item) = std_item(&all, at) {
            if out.ends_with(&[":".to_owned(), ":".to_owned()]) {
                out.truncate(out.len() - 2);
            }
            at = item;
        }
        out.push(all[at].clone());
        at += 1;
    }
    out
}

/// Where the item of the std path starting at `at` is, such as `Rc` in `std::rc::Rc` or `Ok` in
/// `core::result::Result::Ok`. A path to a module or a fn stays as written.
fn std_item(all: &[String], at: usize) -> Option<usize> {
    // `fmt` is the one std module the examples also name through a `use`.
    if !matches!(all[at].as_str(), "std" | "core" | "alloc" | "fmt") {
        return None;
    }
    let next = |at: usize| {
        let follows = all.get(at + 1)? == ":" && all.get(at + 2)? == ":";
        follows.then_some(at + 3).filter(|next| *next < all.len())
    };
    let mut item = next(at)?;
    while all[item].starts_with(char::is_lowercase) {
        item = next(item)?;
    }
    if !all[item].starts_with(char::is_uppercase) {
        return None;
    }
    let variant = next(item).filter(|variant| {
        matches!(
            (all[item].as_str(), all[*variant].as_str()),
            ("Result", "Ok" | "Err") | ("Option", "Some" | "None")
        )
    });
    Some(variant.unwrap_or(item))
}

/// The first place two token lists differ, with what surrounds it.
fn first_difference(left: &[String], right: &[String]) -> String {
    let at = left
        .iter()
        .zip(right)
        .position(|(left, right)| left != right)
        .unwrap_or(left.len().min(right.len()));
    let around = |tokens: &[String]| {
        let end = tokens.len().min(at + 15);
        tokens[at.saturating_sub(10).min(end)..end].join(" ")
    };
    format!("  - {}\n  + {}", around(left), around(right))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Full,
    Partial,
    Unchanged,
    NotExpanded,
}

/// Converts the expansion of `source` back and says how much sugar returned.
fn round_trip(source: &Source) -> Result<(Outcome, String), String> {
    let Ok(expanded) = rustx_core::try_expand(source.tokens.clone()) else {
        return Ok((Outcome::NotExpanded, String::new()));
    };
    let plain = prettyplease::unparse(&expanded);
    let sugared = rustx_core::sugar(&plain)
        .map_err(|err| format!("the expansion does not convert: {err}\n{plain}"))?;
    let again = sugared
        .parse()
        .map_err(syn::Error::from)
        .and_then(rustx_core::try_expand)
        .map_err(|err| format!("the converted text does not expand: {err}\n{sugared}"))?;
    // The printed text is what gets converted; printing may add braces around a match arm.
    let first = comparable(syn::parse_file(&plain).unwrap().into_token_stream());
    let second = comparable(again.into_token_stream());
    if first != second {
        return Err(format!(
            "the second expansion differs from the first\n{}",
            first_difference(&first, &second)
        ));
    }
    if sugared == plain {
        return Ok((Outcome::Unchanged, String::new()));
    }
    let written = comparable(source.tokens.clone());
    let converted = comparable(sugared.parse().unwrap());
    Ok(if written == converted {
        (Outcome::Full, String::new())
    } else {
        (Outcome::Partial, first_difference(&written, &converted))
    })
}

fn expected(name: &str) -> Outcome {
    if FULL.contains(&name) {
        Outcome::Full
    } else if UNCHANGED.contains(&name) {
        Outcome::Unchanged
    } else if NOT_EXPANDED.contains(&name) {
        Outcome::NotExpanded
    } else {
        Outcome::Partial
    }
}

#[test]
fn every_expansion_survives_the_way_back_to_sugar() {
    let mut problems = String::new();
    let mut checked = Vec::new();
    for source in cases().iter().chain(&guide_examples()) {
        let name = source.name.as_str();
        match round_trip(source) {
            Err(problem) => writeln!(problems, "{name}: {problem}").unwrap(),
            Ok((outcome, difference)) if source.is_sugar && outcome != expected(name) => writeln!(
                problems,
                "{name}: expected {:?}, got {outcome:?}\n{difference}",
                expected(name)
            )
            .unwrap(),
            Ok(_) => {}
        }
        if source.is_sugar {
            checked.push(name.to_owned());
        }
    }
    for name in [FULL, UNCHANGED, NOT_EXPANDED].concat() {
        if !checked.iter().any(|checked| checked == name) {
            writeln!(problems, "{name}: listed, but there is no such case").unwrap();
        }
    }
    assert!(problems.is_empty(), "\n{problems}");
}

/// The body of the one `sugar!` call an example consists of, without its indentation.
fn sugar_body(code: &str) -> Option<String> {
    let body = code
        .strip_prefix("rustx::sugar! {\n")?
        .strip_suffix("}\n")?;
    Some(
        body.lines()
            .flat_map(|line| [line.strip_prefix("    ").unwrap_or(line), "\n"])
            .collect(),
    )
}

#[test]
fn the_migration_page_shows_what_the_conversion_prints() {
    let page = std::fs::read_to_string(manifest_dir().join("../../docs/guide/migrate.md")).unwrap();
    let blocks = rust_blocks(&page);
    assert!(blocks.len() >= 2, "no examples");
    for pair in blocks.chunks(2) {
        let [plain, shown] = pair else {
            panic!("an example without its result:\n{}", pair[0]);
        };
        let shown = sugar_body(shown).unwrap_or_else(|| panic!("not a `sugar!` call:\n{shown}"));
        assert_ne!(*plain, shown, "the example converts nothing");
        assert_eq!(rustx_core::sugar(plain).unwrap(), shown);
    }
}
