//! Keeps `SPEC.md` complete and true (T19.23): each pass and each reverse rule has a section, each
//! example expands to the code below it, and the errors listed are those the crate reports.

// The helpers of a test may panic like the test itself; the clippy settings cover only the latter.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const PASSES: &str = include_str!("../src/passes/mod.rs");
const RULES: &str = include_str!("../src/sugar/mod.rs");

/// Pinned errors that rustc or `syn` words itself.
const NOT_OURS: &[&str] = &[
    "expected one of: `for`, parentheses",
    "field default value is only supported in structs with named fields",
    "variable does not need to be mutable",
];

/// Stands for a name or a piece of code of the input in a listed error.
const ANY: char = '…';

fn read(path: impl AsRef<Path>) -> String {
    let path = Path::new(ROOT).join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// The text of `SPEC.md` outside its fenced blocks, and the blocks with their info strings.
struct Page {
    prose: String,
    blocks: Vec<(String, String)>,
}

fn page(text: &str) -> Page {
    let (mut prose, mut blocks) = (String::new(), Vec::new());
    let mut open: Option<(String, String)> = None;
    for line in text.lines() {
        match (&mut open, line.strip_prefix("```")) {
            (None, Some(info)) => open = Some((info.to_owned(), String::new())),
            (Some(_), Some(_)) => blocks.extend(open.take()),
            (Some((_, body)), None) => {
                body.push_str(line);
                body.push('\n');
            }
            (None, None) => {
                prose.push_str(line);
                prose.push('\n');
            }
        }
    }
    assert!(open.is_none(), "a fenced block of SPEC.md is not closed");
    Page { prose, blocks }
}

/// The sections under "Sugar items", each starting with its heading.
fn items() -> Vec<String> {
    let text = read("SPEC.md");
    let items = text.split("\n## Sugar items\n").nth(1).unwrap();
    let items = items.split("\n## ").next().unwrap();
    items.split("\n### ").skip(1).map(str::to_owned).collect()
}

fn heading(section: &str) -> &str {
    section.lines().next().unwrap()
}

/// The names in backticks after `label` in the line of a section that lists its passes.
fn listed(section: &str, label: &str) -> BTreeSet<String> {
    let line = section
        .lines()
        .find(|line| line.starts_with("Passes: "))
        .unwrap_or_else(|| panic!("`{}` names no passes", heading(section)));
    let sentence = line
        .split(". ")
        .find_map(|sentence| sentence.strip_prefix(label));
    sentence
        .into_iter()
        .flat_map(|names| names.split('`').skip(1).step_by(2))
        .map(str::to_owned)
        .collect()
}

fn rules(section: &str) -> BTreeSet<String> {
    let mut rules = listed(section, "Reverse rule: ");
    rules.append(&mut listed(section, "Reverse rules: "));
    rules
}

/// The module of each `module::item` path in `source` that `is_entry` picks.
fn modules(source: &str, is_entry: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"));
    code.flat_map(|line| line.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')))
        .filter_map(|path| path.split_once("::"))
        .filter(|(module, item)| !module.is_empty() && is_entry(item))
        .map(|(module, _)| module.to_owned())
        .collect()
}

#[test]
fn every_pass_has_a_section() {
    let registered = modules(PASSES, |item| matches!(item, "rewrite" | "lower"));
    let described: BTreeSet<String> = items()
        .iter()
        .flat_map(|section| listed(section, "Passes: "))
        .collect();
    assert!(registered.len() > 20, "{registered:?}");
    assert_eq!(described, registered);
}

#[test]
fn every_reverse_rule_has_a_section_and_every_item_without_one_a_reason() {
    let registry = RULES
        .split("const RULES: &[&dyn ReverseRule] = &[")
        .nth(1)
        .and_then(|rest| rest.split("\n];").next())
        .unwrap();
    let registered = modules(registry, |_| true);
    let items = items();
    let described: BTreeSet<String> = items.iter().flat_map(|section| rules(section)).collect();
    assert!(registered.len() > 10, "{registered:?}");
    assert_eq!(described, registered);

    let text = read("SPEC.md");
    let contract = text.split("\n## Conversion contract\n").nth(1).unwrap();
    let explained: BTreeSet<&str> = contract
        .lines()
        .filter_map(|line| line.strip_prefix("| ["))
        .map(|row| row.split("](").next().unwrap())
        .collect();
    let without: BTreeSet<&str> = items
        .iter()
        .filter(|section| rules(section).is_empty())
        .map(|section| heading(section))
        .collect();
    assert_eq!(explained, without);
}

#[test]
fn every_item_has_all_parts() {
    for section in items() {
        let heading = heading(&section);
        for part in [
            "**Syntax.**",
            "**Expansion.**",
            "**Errors.**",
            "**Limits.**",
            "```rustx\n",
            "[Problem](problems/",
            "[guide](docs/guide/",
        ] {
            assert_eq!(section.matches(part).count(), 1, "{part} in `{heading}`");
        }
    }
}

/// The anchor of a heading, as GitHub makes it.
fn anchor(heading: &str) -> String {
    heading
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect::<String>()
        .to_lowercase()
}

#[test]
fn every_link_leads_somewhere() {
    let prose = page(&read("SPEC.md")).prose;
    let anchors: BTreeSet<String> = prose
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(|line| anchor(line.trim_start_matches('#').trim()))
        .collect();
    let mut links = 0;
    for target in prose.split("](").skip(1) {
        let target = target.split(')').next().unwrap();
        links += 1;
        if let Some(anchor) = target.strip_prefix('#') {
            assert!(anchors.contains(anchor), "no heading for #{anchor}");
        } else if !target.starts_with("https://") {
            assert!(Path::new(ROOT).join(target).exists(), "no file {target}");
        }
    }
    assert!(links > 50, "{links} links");
}

/// Parsed and printed again, so that layout and trailing commas do not count.
fn formatted(code: &str) -> String {
    prettyplease::unparse(&syn::parse_str(code).unwrap_or_else(|err| panic!("{err}:\n{code}")))
}

#[test]
fn every_example_expands_to_the_code_below_it() {
    let blocks = page(&read("SPEC.md")).blocks;
    let mut examples = 0;
    for (i, (info, sugar)) in blocks.iter().enumerate() {
        if info != "rustx" {
            continue;
        }
        examples += 1;
        let Some((below, expansion)) = blocks.get(i + 1) else {
            panic!("no expansion below:\n{sugar}");
        };
        assert_eq!(below, "rust", "no expansion below:\n{sugar}");
        let file = rustx_core::try_expand(sugar.parse().unwrap())
            .unwrap_or_else(|err| panic!("{err}:\n{sugar}"));
        assert_eq!(
            formatted(&file.to_token_stream().to_string()),
            formatted(expansion)
        );
    }
    assert_eq!(examples, items().len());
}

fn listed_errors() -> Vec<String> {
    page(&read("SPEC.md"))
        .blocks
        .into_iter()
        .filter(|(info, _)| info == "text errors")
        .flat_map(|(_, body)| body.lines().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

/// Whether `message` is `pattern` with some text for each [`ANY`].
fn matches(pattern: &str, message: &str) -> bool {
    let mut parts = pattern.split(ANY);
    let Some(mut rest) = message.strip_prefix(parts.next().unwrap()) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

#[test]
fn a_placeholder_matches_text_and_nothing_else_does() {
    assert!(matches("`…` has `…`, twice", "`a` has `b`, twice"));
    assert!(matches("unknown", "unknown"));
    assert!(!matches("unknown", "unknown flag"));
    assert!(!matches("`…` has `…`", "`a` is `b`"));
    assert!(!matches("`…` has one", "`a` has one more"));
}

fn files(dir: PathBuf, extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.append(&mut files(path, extension));
        } else if path.extension().is_some_and(|found| found == extension) {
            found.push(path);
        }
    }
    found
}

/// The first lines of the errors that the compile-fail tests of `rustx` pin.
fn pinned_errors() -> BTreeSet<String> {
    files(Path::new(ROOT).join("crates/rustx/tests/fail"), "stderr")
        .iter()
        .flat_map(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            text.lines()
                .filter_map(|line| line.strip_prefix("error: "))
                .filter(|line| !NOT_OURS.iter().any(|other| line.starts_with(other)))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn every_pinned_error_is_listed() {
    let listed = listed_errors();
    let pinned = pinned_errors();
    assert!(pinned.len() > 100, "{} errors", pinned.len());
    let missing: Vec<&String> = pinned
        .iter()
        .filter(|error| !listed.iter().any(|pattern| matches(pattern, error)))
        .collect();
    assert!(missing.is_empty(), "not in SPEC.md: {missing:#?}");
}

fn string_literals(tokens: TokenStream, out: &mut Vec<String>) {
    for token in tokens {
        match token {
            TokenTree::Group(group) => string_literals(group.stream(), out),
            TokenTree::Literal(literal) => {
                if let syn::Lit::Str(text) = syn::Lit::new(literal) {
                    out.push(text.value());
                }
            }
            _ => {}
        }
    }
}

#[test]
fn every_listed_error_is_in_the_source() {
    let mut texts = Vec::new();
    for path in files(Path::new(ROOT).join("crates/rustx-core/src"), "rs") {
        let source = std::fs::read_to_string(path).unwrap();
        string_literals(source.parse().unwrap(), &mut texts);
    }
    // A format string doubles its braces.
    let unescaped = texts
        .iter()
        .map(|text| text.replace("{{", "{").replace("}}", "}"))
        .collect::<Vec<_>>();
    texts.extend(unescaped);
    // Some messages are put together from several strings, so the tests that pin them count too.
    texts.extend(pinned_errors());
    let stale: Vec<String> = listed_errors()
        .into_iter()
        .filter(|pattern| !texts.iter().any(|text| matches(pattern, text)))
        .collect();
    assert!(stale.is_empty(), "no longer reported: {stale:#?}");
}
