mod analyze;
pub mod config;
pub mod markdown;
pub mod names;
mod parse;
mod record_keys;
mod symbols;
mod tagged_strings;
mod trailing_commas;
pub mod utf16;
mod workspace;

pub use config::{Config, ConfigError, Scope};
pub use gram_diagnostics::{Diagnostic, FileResult, LintResult, Position, Range, Severity};
pub use parse::parse;
pub use symbols::SymbolIndex;

pub mod lint {
    use std::path::Path;

    pub use gram_diagnostics::{Diagnostic, Severity};

    pub struct LintOptions {
        pub strict: bool,
    }

    pub fn lint_source(source: &str, _opts: &LintOptions) -> Vec<Diagnostic> {
        let (_, raw) = crate::analyze::analyze_source(source);
        raw.iter()
            .map(|d| crate::analyze::to_public(source, d))
            .collect()
    }

    /// Lint `files` (`(relative_path, source)`) as one workspace: names resolve across files, which
    /// are ordered by relative path (bytewise). Returns diagnostics per file, in input order.
    /// Strictness only affects exit codes, so it is not a parameter here.
    pub fn lint_workspace(files: &[(String, String)]) -> Vec<Vec<Diagnostic>> {
        crate::workspace::analyze_workspace(files)
            .iter()
            .zip(files)
            .map(|(raw, (_, src))| {
                raw.iter()
                    .map(|d| crate::analyze::to_public(src, d))
                    .collect()
            })
            .collect()
    }

    pub fn lint_file(path: &Path, opts: &LintOptions) -> anyhow::Result<Vec<Diagnostic>> {
        let source = std::fs::read_to_string(path)?;
        Ok(lint_source(&source, opts))
    }
}
