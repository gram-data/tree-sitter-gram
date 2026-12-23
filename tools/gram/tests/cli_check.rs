use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;
use tempfile::NamedTempFile;

fn gram() -> Command {
    Command::cargo_bin("gram").unwrap()
}

#[test]
fn valid_file_exits_zero() {
    gram()
        .args(["check", "tests/fixtures/valid.gram"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty());
}

#[test]
fn invalid_file_exits_one() {
    gram()
        .args(["check", "tests/fixtures/invalid.gram"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("error"));
}

#[test]
fn invalid_file_reports_filename() {
    gram()
        .args(["check", "tests/fixtures/invalid.gram"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("invalid.gram"));
}

#[test]
fn expression_valid_exits_zero() {
    gram()
        .args(["check", "-e", "(alice)-[:KNOWS]->(bob)"])
        .assert()
        .success();
}

#[test]
fn expression_invalid_exits_one() {
    gram()
        .args(["check", "-e", "(alice)-[:KNOWS->(bob)"])
        .assert()
        .code(1);
}

#[test]
fn json_output_has_schema_version() {
    let output = gram()
        .args(["check", "--json", "tests/fixtures/valid.gram"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json: serde_json::Value = serde_json::from_slice(&output).expect("valid JSON");
    assert_eq!(json["schema_version"], 1);
    assert!(json["tool"].as_str().unwrap_or("").starts_with("gram/"));
    assert!(json["files"].is_array());
}

#[test]
fn json_output_invalid_file_has_diagnostics() {
    let output = gram()
        .args(["check", "--json", "tests/fixtures/invalid.gram"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let json: serde_json::Value = serde_json::from_slice(&output).expect("valid JSON");
    let files = json["files"].as_array().expect("files array");
    assert!(!files.is_empty());
    let diags = files[0]["diagnostics"]
        .as_array()
        .expect("diagnostics array");
    assert!(!diags.is_empty());
    assert_eq!(diags[0]["severity"], "error");
}

#[test]
fn tree_output_is_sexp() {
    gram()
        .args(["check", "--tree", "tests/fixtures/valid.gram"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("("));
}

#[test]
fn directory_with_gram_files() {
    gram().args(["check", "tests/fixtures/"]).assert().code(1); // invalid.gram is in there
}

#[test]
fn empty_directory_exits_zero() {
    let dir = tempfile::tempdir().unwrap();
    gram()
        .args(["check", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains("no .gram files"));
}

#[test]
fn stdin_valid_exits_zero() {
    gram()
        .args(["check"])
        .write_stdin("(a)-[:R]->(b)\n")
        .assert()
        .success();
}

#[test]
fn stdin_invalid_exits_one() {
    gram()
        .args(["check"])
        .write_stdin("(a)-[:R->(b)\n")
        .assert()
        .code(1);
}

#[test]
fn strict_flag_treats_warnings_as_errors() {
    // A valid file should have no warnings so --strict still exits 0
    gram()
        .args(["check", "--strict", "tests/fixtures/valid.gram"])
        .assert()
        .success();
}

#[test]
fn multiple_files_all_checked() {
    gram()
        .args([
            "check",
            "tests/fixtures/valid.gram",
            "tests/fixtures/invalid.gram",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("invalid.gram"));
}

#[test]
fn tempfile_valid_content() {
    let mut f = NamedTempFile::with_suffix(".gram").unwrap();
    writeln!(f, "(x:Foo)-[:BAR]->(y:Baz)").unwrap();
    gram()
        .args(["check", f.path().to_str().unwrap()])
        .assert()
        .success();
}

fn lint_rules(expr: &str) -> Vec<String> {
    let out = gram()
        .args(["lint", "--json", "-e", expr])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    v["files"][0]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["rule"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn adjacent_tagged_strings_have_no_gap_warning() {
    for expr in [
        "(n {a: md`y`})",
        "(n {a: ```md\nx\n```})",
        "(n {a: ```md  \nx\n```})",
    ] {
        assert!(
            lint_rules(expr).is_empty(),
            "unexpected diagnostics for {expr:?}"
        );
    }
}

#[test]
fn loose_tagged_strings_warn() {
    for expr in [
        "(n {a: md `y`})",
        "(n {a: md\n`y`})",
        "(n {a: md// c\n`y`})",
        "(n {a: ``` md\nx\n```})",
        "(n {a: ```md// c\nx\n```})",
    ] {
        assert_eq!(
            lint_rules(expr),
            vec!["tagged-string-gap"],
            "expected one tagged-string-gap for {expr:?}"
        );
    }
}

#[test]
fn tagged_string_gap_is_a_warning_not_an_error() {
    let expr = "(n {a: md `y`})";
    gram().args(["lint", "-e", expr]).assert().success();
    gram()
        .args(["lint", "--strict", "-e", expr])
        .assert()
        .code(1);
}

#[test]
fn trailing_comma_warns_in_records_maps_and_arrays() {
    for expr in [
        "(n {a: 1,})",
        "(n {a: 1, b: 2, })",
        "(n {a: [1, 2,]})",
        "(n {m: {k: 1,}})",
        "(n {a: 1, // note\n})",
    ] {
        assert_eq!(
            lint_rules(expr),
            vec!["trailing-comma"],
            "expected one trailing-comma for {expr:?}"
        );
    }
}

#[test]
fn no_trailing_comma_no_warning() {
    for expr in [
        "(n {a: 1})",
        "(n {a: 1, b: 2})",
        "(n {a: [1, 2]})",
        "(n {})",
        "(n {a: []})",
    ] {
        assert!(
            lint_rules(expr).is_empty(),
            "unexpected diagnostics for {expr:?}"
        );
    }
}

#[test]
fn trailing_comma_is_a_warning_not_an_error() {
    let expr = "(n {a: 1,})";
    gram().args(["lint", "-e", expr]).assert().success();
    gram()
        .args(["lint", "--strict", "-e", expr])
        .assert()
        .code(1);
}

fn lint_expr(expr: &str) -> assert_cmd::assert::Assert {
    gram().args(["lint", "-e", expr]).assert()
}

#[test]
fn duplicate_across_nesting_is_an_error_with_location() {
    lint_expr("(a:Person)\n[s | (a:Employee)]\n")
        .code(1)
        .stderr(predicate::str::contains(
            "duplicate definition of `a` (first defined at 1:2)",
        ));
}

#[test]
fn duplicate_relationship_name_is_an_error() {
    lint_expr("(a)-[r:KNOWS]->(b)\n(c)-[r:LIKES]->(d)\n")
        .code(1)
        .stderr(predicate::str::contains("duplicate definition of `r`"));
}

#[test]
fn integer_and_backtick_names_are_the_same_name() {
    lint_expr("(1:X)\n(`1`:Y)\n")
        .code(1)
        .stderr(predicate::str::contains("duplicate definition of `1`"));
}

#[test]
fn bare_node_then_qualified_is_not_a_duplicate() {
    lint_expr("(a)\n(a:Person)\n(a)\n").success();
}

#[test]
fn unresolved_reference_is_a_warning() {
    let expr = "[s | a, b]\n(a:Person)\n";
    lint_expr(expr)
        .success()
        .stderr(predicate::str::contains("unresolved reference `b`"));
    gram()
        .args(["lint", "--strict", "-e", expr])
        .assert()
        .code(1);
}

#[test]
fn resolved_reference_is_clean() {
    lint_expr("[s | a]\n(a)\n")
        .success()
        .stderr(predicate::str::is_empty());
}
