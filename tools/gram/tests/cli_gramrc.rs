//! `.gramrc` policy and workspace scope (spec 011).

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

fn gram() -> Command {
    Command::cargo_bin("gram").unwrap()
}

fn tree(files: &[(&str, &str)]) -> TempDir {
    let d = TempDir::new().unwrap();
    for (p, c) in files {
        let path = d.path().join(p);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, c).unwrap();
    }
    d
}

const REF: &str = "[s | a]\n";
const DEF: &str = "(a:Person)\n";

#[test]
fn file_scope_is_the_default_so_cross_file_references_are_unresolved() {
    let d = tree(&[("a.gram", DEF), ("b.gram", REF)]);
    gram()
        .args(["lint"])
        .arg(d.path())
        .assert()
        .success()
        .stderr(predicate::str::contains("unresolved reference `a`"));
}

#[test]
fn workspace_scope_resolves_across_a_directory_but_not_listed_files() {
    let d = tree(&[
        (".gramrc", "{ scope: \"workspace\" }"),
        ("a.gram", DEF),
        ("b.gram", REF),
    ]);
    gram()
        .arg("lint")
        .arg(d.path())
        .assert()
        .success()
        .stderr(predicate::str::is_empty());
    gram()
        .arg("lint")
        .arg(d.path().join("b.gram"))
        .assert()
        .success()
        .stderr(predicate::str::contains("unresolved reference `a`"));
}

#[test]
fn workspace_cross_file_duplicate_is_reported_on_the_later_file() {
    let d = tree(&[
        (".gramrc", "{ scope: workspace }"),
        ("a.gram", "(a:X)\n"),
        ("b.gram", "(a:Y)\n"),
    ]);
    let out = gram().arg("lint").arg(d.path()).assert().code(1);
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        err.contains("duplicate definition of `a` (first defined at a.gram:1:2)"),
        "{err}"
    );
    assert!(err.contains("b.gram"), "{err}");
}

#[test]
fn workspace_bare_definitions_go_to_the_first_sorted_file() {
    let d = tree(&[
        (".gramrc", "{ scope: workspace }"),
        ("b.gram", "(a)\n"),
        ("a.gram", "(a)\n"),
        ("c.gram", "[s | a]\n"),
    ]);
    let out = gram()
        .args(["lint", "--json"])
        .arg(d.path())
        .assert()
        .success();
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 3);
    for f in files {
        assert!(f["diagnostics"].as_array().unwrap().is_empty(), "{f}");
    }
}

#[test]
fn strict_from_gramrc_makes_warnings_fail() {
    let d = tree(&[(".gramrc", "{ strict: true }"), ("a.gram", REF)]);
    gram().arg("lint").arg(d.path()).assert().code(1);
    gram()
        .arg("lint")
        .arg(d.path().join("a.gram"))
        .assert()
        .code(1);
}

#[test]
fn nearest_gramrc_wins_with_no_layering() {
    let d = tree(&[
        (".gramrc", "{ strict: true }"),
        ("sub/.gramrc", "{}"),
        ("sub/a.gram", REF),
    ]);
    gram()
        .arg("lint")
        .arg(d.path().join("sub"))
        .assert()
        .success();
}

#[test]
fn fatal_gramrc_exits_two_with_a_position() {
    for bad in ["{ nope: 1 }", "{ scope: \"x\" }", "(a)\n", "{ strict: true"] {
        let d = tree(&[(".gramrc", bad), ("a.gram", DEF)]);
        gram()
            .arg("lint")
            .arg(d.path())
            .assert()
            .code(2)
            .stderr(predicate::str::contains(".gramrc:1:"));
    }
}

#[test]
fn gramrc_warnings_are_reported_but_not_fatal() {
    let d = tree(&[(".gramrc", "{ strict: false, }"), ("a.gram", DEF)]);
    gram()
        .arg("lint")
        .arg(d.path())
        .assert()
        .success()
        .stderr(predicate::str::contains(".gramrc:1:").and(predicate::str::contains("warning")));
}

#[test]
fn directory_walk_skips_gramrc_but_an_explicit_path_is_linted() {
    let d = tree(&[(".gramrc", "{ strict: true }"), ("a.gram", DEF)]);
    gram()
        .args(["lint", "--json"])
        .arg(d.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("a.gram").and(predicate::str::contains(".gramrc").not()));
    gram()
        .args(["lint", "--json"])
        .arg(d.path().join(".gramrc"))
        .assert()
        .success()
        .stdout(predicate::str::contains(".gramrc"));
}

#[test]
fn explicit_non_gram_file_is_linted_as_gram() {
    let d = tree(&[("notes.txt", "not (gram")]);
    gram()
        .arg("lint")
        .arg(d.path().join("notes.txt"))
        .assert()
        .code(1);
}

#[test]
fn file_scope_walk_applies_each_files_nearest_gramrc() {
    let d = tree(&[
        (".gramrc", "{ strict: false }"),
        ("sub/.gramrc", "{ strict: true }"),
        ("sub/a.gram", REF),
    ]);
    gram().arg("lint").arg(d.path()).assert().code(1);
}

#[test]
fn workspace_subdirectory_lint_notes_errors_hidden_outside_it() {
    let d = tree(&[
        (".gramrc", "{ scope: workspace }"),
        ("bad.gram", "(a"),
        ("sub/ok.gram", "(b:X)\n"),
    ]);
    gram()
        .arg("lint")
        .arg(d.path().join("sub"))
        .assert()
        .success()
        .stderr(predicate::str::contains("1 other file(s) in the workspace"));
}
