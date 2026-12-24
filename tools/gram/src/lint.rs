use ariadne::{sources, Color, Label, Report, ReportKind};
use clap::Args;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::analyze;
use crate::config::{Config, Scope};
use crate::workspace;
use gram_diagnostics::{FileResult, LintResult};

#[derive(Args)]
#[command(about = "Lint .gram files for parse and semantic errors")]
pub struct LintArgs {
    /// Lint an inline gram expression
    #[arg(short = 'e', long = "expression")]
    pub expression: Option<String>,

    /// Output diagnostics as machine-readable JSON
    #[arg(long, conflicts_with = "tree")]
    pub json: bool,

    /// Output the parse tree as an s-expression
    #[arg(long, conflicts_with = "json")]
    pub tree: bool,

    /// Treat warnings as errors (exit non-zero on any diagnostic)
    #[arg(long)]
    pub strict: bool,

    /// Files, directories, or paths to lint (omit to read from stdin)
    #[arg(num_args = 0..)]
    pub paths: Vec<PathBuf>,
}

struct SourceResult {
    path: String,
    source: String,
    diags: Vec<analyze::Diagnostic>,
    /// Warnings fail the run for this file (CLI `--strict` or its governing `.gramrc`).
    strict: bool,
}

pub fn run(args: LintArgs) -> i32 {
    if args.tree {
        return run_tree(&args);
    }

    let mut results: Vec<SourceResult> = Vec::new();

    if let Some(expr) = &args.expression {
        let mut r = analyze_path(expr.clone(), "-e".to_string());
        r.strict = args.strict;
        results.push(r);
    } else if args.paths.is_empty() {
        match read_stdin() {
            Ok(src) => {
                let mut r = analyze_path(src, "-".to_string());
                r.strict = args.strict;
                results.push(r);
            }
            Err(e) => {
                eprintln!("error reading stdin: {e}");
                return 2;
            }
        }
    } else {
        for path in &args.paths {
            let ok = if path.is_dir() {
                lint_dir(path, &args, &mut results)
            } else {
                lint_file_path(path, &args, &mut results)
            };
            if let Err(code) = ok {
                return code;
            }
        }
    }

    let has_errors = results.iter().any(|r| {
        r.diags
            .iter()
            .any(|d| matches!(d.severity, analyze::DiagnosticSeverity::Error))
    });
    let strict_warnings = results.iter().any(|r| {
        r.strict
            && r.diags
                .iter()
                .any(|d| matches!(d.severity, analyze::DiagnosticSeverity::Warning))
    });

    if args.json {
        let result = LintResult {
            schema_version: 1,
            tool: format!("gram/{}", env!("CARGO_PKG_VERSION")),
            files: results.iter().map(to_file_result).collect(),
        };
        match serde_json::to_string_pretty(&result) {
            Ok(json) => println!("{json}"),
            Err(e) => {
                eprintln!("error serializing JSON: {e}");
                return 2;
            }
        }
    } else {
        print_pretty(&results);
    }

    if has_errors || strict_warnings {
        1
    } else {
        0
    }
}

fn analyze_path(source: String, path: String) -> SourceResult {
    let (_, diags) = analyze::analyze_source(&source);
    SourceResult {
        path,
        source,
        diags,
        strict: false,
    }
}

/// Find the `.gramrc` governing `start`, printing a fatal config error and any config warnings.
/// `Err(2)` means a fatal config error.
fn load_config(start: &Path) -> Result<Option<(PathBuf, Config)>, i32> {
    match Config::discover(start) {
        Ok(Some((path, cfg))) => {
            for (line, col, msg) in &cfg.warnings {
                eprintln!("{}:{line}:{col}: warning: {msg}", path.display());
            }
            Ok(Some((path, cfg)))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            eprintln!("error: {e}");
            Err(2)
        }
    }
}

fn read(path: &Path) -> Result<String, i32> {
    std::fs::read_to_string(path).map_err(|e| {
        eprintln!("{}: {e}", path.display());
        2
    })
}

fn gram_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("gram"))
        .map(|e| e.into_path())
        .collect();
    files.sort_by(|a, b| {
        a.as_os_str()
            .as_encoded_bytes()
            .cmp(b.as_os_str().as_encoded_bytes())
    });
    files
}

/// An individually listed file is independent data: it is resolved on its own.
fn lint_file_path(path: &Path, args: &LintArgs, out: &mut Vec<SourceResult>) -> Result<(), i32> {
    let cfg = load_config(path)?.map(|(_, c)| c).unwrap_or_default();
    let mut r = analyze_path(read(path)?, path.display().to_string());
    r.strict = args.strict || cfg.strict;
    out.push(r);
    Ok(())
}

/// A directory is a composite. In `file` scope each file is still resolved alone; in `workspace`
/// scope every `.gram` file under the governing `.gramrc` directory is resolved together, and the
/// files under `dir` are reported.
fn lint_dir(dir: &Path, args: &LintArgs, out: &mut Vec<SourceResult>) -> Result<(), i32> {
    let governing = load_config(dir)?;
    let cfg = governing
        .as_ref()
        .map(|(_, c)| c.clone())
        .unwrap_or_default();
    let strict = args.strict || cfg.strict;
    let targets = gram_files_under(dir);
    if targets.is_empty() {
        eprintln!("note: no .gram files found in {}", dir.display());
        return Ok(());
    }

    if cfg.scope == Scope::Workspace {
        let root = governing
            .as_ref()
            .and_then(|(p, _)| p.parent().map(Path::to_path_buf))
            .expect("workspace scope comes from a .gramrc");
        let members = gram_files_under(&root);
        let mut inputs = Vec::new();
        let canon = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let under_dir = |m: &Path| std::fs::canonicalize(m).is_ok_and(|c| c.starts_with(&canon));
        for m in &members {
            let rel = m
                .strip_prefix(&root)
                .unwrap_or(m)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            // A file outside `dir` only contributes names; if it is unreadable, say so and go on.
            let source = if under_dir(m) {
                read(m)?
            } else {
                std::fs::read_to_string(m).unwrap_or_else(|e| {
                    eprintln!("note: {}: {e} (skipped for name resolution)", m.display());
                    String::new()
                })
            };
            inputs.push((rel, source));
        }
        let diags = workspace::analyze_workspace(&inputs);
        let mut hidden = 0usize;
        for ((m, (_, source)), diags) in members.into_iter().zip(inputs).zip(diags) {
            if under_dir(&m) {
                out.push(SourceResult {
                    path: m.display().to_string(),
                    source,
                    diags,
                    strict,
                });
            } else if diags
                .iter()
                .any(|d| matches!(d.severity, analyze::DiagnosticSeverity::Error))
            {
                hidden += 1;
            }
        }
        if hidden > 0 {
            eprintln!(
                "note: {hidden} other file(s) in the workspace at {} have errors; lint that directory to see them",
                root.display()
            );
        }
    } else {
        // File scope: each file answers to its own nearest `.gramrc`.
        for f in targets {
            lint_file_path(&f, args, out)?;
        }
    }
    Ok(())
}

fn to_file_result(r: &SourceResult) -> FileResult {
    let diagnostics = r
        .diags
        .iter()
        .map(|d| analyze::to_public(&r.source, d))
        .collect();
    FileResult {
        path: r.path.clone(),
        diagnostics,
    }
}

fn print_pretty(results: &[SourceResult]) {
    for r in results {
        for d in &r.diags {
            let kind = match d.severity {
                analyze::DiagnosticSeverity::Error => ReportKind::Error,
                analyze::DiagnosticSeverity::Warning => ReportKind::Warning,
            };
            let color = match d.severity {
                analyze::DiagnosticSeverity::Error => Color::Red,
                analyze::DiagnosticSeverity::Warning => Color::Yellow,
            };

            let start = byte_to_char(&r.source, d.start_byte);
            let end = byte_to_char(&r.source, d.end_byte).max(start + 1);

            let mut report = Report::build(kind, (r.path.clone(), start..end))
                .with_message(&d.message)
                .with_label(
                    Label::new((r.path.clone(), start..end))
                        .with_message(&d.message)
                        .with_color(color),
                );

            if let Some(code) = &d.code {
                report = report.with_code(code);
            }

            report
                .finish()
                .eprint(sources([(r.path.clone(), r.source.as_str())]))
                .ok();
        }
    }
}

fn byte_to_char(s: &str, byte: usize) -> usize {
    let byte = byte.min(s.len());
    let byte = (0..=byte)
        .rev()
        .find(|&i| s.is_char_boundary(i))
        .unwrap_or(0);
    s[..byte].chars().count()
}

fn run_tree(args: &LintArgs) -> i32 {
    if args.paths.len() > 1 {
        eprintln!("error: --tree accepts at most one input");
        return 2;
    }
    let src = if let Some(expr) = &args.expression {
        expr.clone()
    } else if args.paths.is_empty() {
        match read_stdin() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error reading stdin: {e}");
                return 2;
            }
        }
    } else {
        match std::fs::read_to_string(&args.paths[0]) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{}: {e}", args.paths[0].display());
                return 2;
            }
        }
    };

    let tree = crate::parse::parse(&src);
    println!("{}", tree.root_node().to_sexp());
    0
}

fn read_stdin() -> io::Result<String> {
    let mut buf = String::new();
    io::stdin().read_to_string(&mut buf)?;
    Ok(buf)
}
