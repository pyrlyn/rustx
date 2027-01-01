//! Follows `skills/rustx-migrate/SKILL.md` on a crate, step by step, so its commands and files
//! stay right.
#![cfg(unix)]
// `allow-unwrap-in-tests` only covers `#[test]` fns; the helpers below are test code as well.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const DOCS: &str = "https://github.com/pyrlyn/rustx/blob/main/";

const MANIFEST: &str = "\
[package]
name = \"stats\"
version = \"0.0.0\"
edition = \"2024\"

[workspace]
";
const LIB: &str = "pub mod stats;\n";
const STATS: &str = "\
//! Sums of numbers in text.

use std::num::ParseIntError;

/// The sum of the numbers between commas.
pub fn sum(text: &str) -> Result<u32, ParseIntError> {
    // An empty part is an error.
    let mut sum = 0;
    for part in text.split(',') {
        sum += part.trim().parse::<u32>()?;
    }
    Ok(sum)
}
";
const TEST: &str = "\
#[test]
fn sums() {
    assert_eq!(stats::stats::sum(\"1, 2\"), Ok(3));
    assert!(stats::stats::sum(\"1,,2\").is_err());
}
";

fn skill() -> String {
    std::fs::read_to_string(Path::new(ROOT).join("skills/rustx-migrate/SKILL.md")).unwrap()
}

/// The fenced blocks of `language` in the section whose heading starts with `number`.
fn blocks(skill: &str, number: u32, language: &str) -> Vec<String> {
    let section = skill
        .split("\n## ")
        .find(|section| section.starts_with(&format!("{number}. ")))
        .unwrap();
    section
        .split(&format!("\n```{language}\n"))
        .skip(1)
        .map(|rest| rest.split("\n```").next().unwrap().to_owned())
        .collect()
}

struct Crate(PathBuf);

impl Crate {
    fn new() -> Crate {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skill-crate");
        let _ = std::fs::remove_dir_all(&dir);
        let new = Crate(dir);
        new.write("Cargo.toml", MANIFEST);
        new.write("src/lib.rs", LIB);
        new.write("src/stats.rs", STATS);
        new.write("tests/sums.rs", TEST);
        new.lock();
        new
    }

    /// Takes the versions of this workspace, which Cargo has fetched already.
    fn lock(&self) {
        let versions = std::fs::read_to_string(Path::new(ROOT).join("Cargo.lock")).unwrap();
        self.write("Cargo.lock", &versions);
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }

    /// Runs each command of the `sh` blocks of a step and returns the exit codes and the output.
    fn run(&self, step: u32) -> Vec<(i32, String)> {
        let commands = blocks(&skill(), step, "sh").join("\n");
        assert!(!commands.is_empty(), "step {step} has no commands");
        let tools = Path::new(env!("CARGO_BIN_EXE_rustx-cli")).parent().unwrap();
        let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
        commands
            .lines()
            .map(|command| {
                let out = Command::new("sh")
                    .args(["-c", command])
                    .current_dir(&self.0)
                    .env("PATH", &path)
                    .env("CARGO_TARGET_DIR", self.0.join("target"))
                    .env("CARGO_NET_OFFLINE", "true")
                    .output()
                    .unwrap();
                let text = [out.stdout, out.stderr].concat();
                let text = format!("$ {command}\n{}", String::from_utf8_lossy(&text));
                (out.status.code().unwrap(), text)
            })
            .collect()
    }

    fn succeeds(&self, step: u32) {
        for (code, text) in self.run(step) {
            assert_eq!(code, 0, "{text}");
        }
    }
}

#[test]
fn the_steps_of_the_skill_move_a_crate() {
    let skill = skill();
    let moved = Crate::new();
    moved.succeeds(1);

    let [convert, diff, expand] = moved.run(2).try_into().unwrap();
    assert_eq!(convert.0, 0, "{}", convert.1);
    // `diff` exits with 1 for two files that differ.
    assert_eq!(diff.0, 1, "{}", diff.1);
    assert!(diff.1.contains("-> u32 throws ParseIntError"), "{}", diff.1);
    assert_eq!(expand.0, 0, "{}", expand.1);
    assert!(
        expand
            .1
            .contains("-> ::core::result::Result<u32, ParseIntError>"),
        "{}",
        expand.1
    );

    // Step 3 with the crates of this workspace in place of the tag.
    let [dependencies] = blocks(&skill, 3, "toml").try_into().unwrap();
    let tag = "git = \"https://github.com/pyrlyn/rustx\", tag = \"v0.1.0\"";
    assert_eq!(dependencies.matches(tag).count(), 2);
    let mut manifest = MANIFEST.to_owned();
    for line in dependencies.lines() {
        let name = line.split(" =").next().unwrap();
        let here = format!("path = \"{ROOT}/crates/{name}\"");
        manifest.push_str(&line.replace(tag, &here));
        manifest.push('\n');
    }
    moved.write("Cargo.toml", &manifest);
    moved.lock();
    let [build, include] = blocks(&skill, 3, "rust").try_into().unwrap();
    moved.write("build.rs", &build);
    let sugar = moved.read("src/stats.rustx");
    let (docs, items) = sugar.split_once("\n\n").unwrap();
    assert!(docs.starts_with("//!"), "{docs}");
    moved.write("src/stats.rustx", items);
    moved.write("src/stats.rs", &format!("{docs}\n\n{include}\n"));

    moved.succeeds(4);
    // The tests ran the sugar: a change of the `.rustx` file reaches them.
    moved.write("src/stats.rustx", &items.replace("sum += ", "sum = "));
    let [(compiled, _), (passed, text)] = moved.run(4).try_into().unwrap();
    assert_eq!(compiled, 0);
    assert_ne!(passed, 0, "{text}");
    assert!(text.contains("sums ... FAILED"), "{text}");
}

#[test]
fn the_skill_has_its_frontmatter_and_links_to_pages_that_exist() {
    let skill = skill();
    let frontmatter = skill
        .strip_prefix("---\n")
        .unwrap()
        .split("\n---\n")
        .next()
        .unwrap();
    assert!(
        frontmatter.starts_with("name: rustx-migrate\n"),
        "{frontmatter}"
    );
    let description = frontmatter.split("\ndescription: ").nth(1).unwrap();
    // The limit of the Agent Skills format.
    assert!(
        (1..=1024).contains(&description.len()),
        "{}",
        description.len()
    );

    let pages: Vec<_> = skill
        .split(DOCS)
        .skip(1)
        .map(|rest| rest.split(')').next().unwrap())
        .collect();
    assert!(pages.len() > 5, "{pages:?}");
    for page in pages {
        assert!(
            Path::new(ROOT).join(page).is_file(),
            "{page} does not exist"
        );
    }
}
