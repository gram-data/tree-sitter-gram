//! `.gramrc`: one top-level record that sets policy for a directory.
//!
//! Strict and exclusive: unknown keys, duplicate keys, wrong types or values, extra patterns and
//! syntax errors are all fatal. Lint *warnings* in the file (e.g. a trailing comma) are reported
//! but not fatal. Reading a `.gramrc` never consults another `.gramrc`.

use std::fmt;
use std::path::{Path, PathBuf};

use tree_sitter::Node;

use crate::analyze::{self, DiagnosticSeverity};
use crate::utf16;

pub const CONFIG_FILE_NAME: &str = ".gramrc";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// Each file is resolved on its own.
    #[default]
    File,
    /// A directory of files is resolved as one composite.
    Workspace,
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub scope: Scope,
    pub strict: bool,
    /// Non-fatal lint findings in the `.gramrc` itself: `(line, column, message)`, 1-based.
    pub warnings: Vec<(u32, u32, String)>,
}

#[derive(Debug, Clone)]
pub struct ConfigError {
    pub path: Option<PathBuf>,
    /// 1-based.
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(p) => write!(
                f,
                "{}:{}:{}: {}",
                p.display(),
                self.line,
                self.column,
                self.message
            ),
            None => write!(f, "{}:{}: {}", self.line, self.column, self.message),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Parse and validate the text of a `.gramrc`.
    pub fn parse(text: &str) -> Result<Config, ConfigError> {
        let (tree, diags) = analyze::analyze_source(text);
        let pos = |byte: usize| {
            let ((l, c), _) = utf16::byte_range_to_lsp_range(text, byte, byte);
            (l + 1, c + 1)
        };
        let err = |byte: usize, message: String| {
            let (line, column) = pos(byte);
            ConfigError {
                path: None,
                line,
                column,
                message,
            }
        };

        if let Some(d) = diags
            .iter()
            .find(|d| matches!(d.severity, DiagnosticSeverity::Error))
        {
            return Err(err(d.start_byte, d.message.clone()));
        }

        let root = tree.root_node();
        let src = text.as_bytes();
        let mut record = None;
        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            match child.kind() {
                "comment" => {}
                "record"
                    if root.child_by_field_name("root").map(|r| r.id()) == Some(child.id()) =>
                {
                    record = Some(child)
                }
                _ => {
                    return Err(err(
                        child.start_byte(),
                        "`.gramrc` must contain only a single top-level record".into(),
                    ))
                }
            }
        }

        let mut config = Config::default();
        let mut seen: Vec<String> = Vec::new();
        if let Some(record) = record {
            let mut c = record.walk();
            for prop in record
                .children(&mut c)
                .filter(|n| n.kind() == "record_property")
            {
                let key_node = prop.child_by_field_name("key").unwrap();
                let key = key_text(key_node, src);
                if seen.contains(&key) {
                    return Err(err(key_node.start_byte(), format!("duplicate key `{key}`")));
                }
                seen.push(key.clone());
                let value = prop.child_by_field_name("value").unwrap();
                match key.as_str() {
                    "scope" => {
                        config.scope = match word(value, src).as_deref() {
                            Some("file") => Scope::File,
                            Some("workspace") => Scope::Workspace,
                            _ => {
                                return Err(err(
                                    value.start_byte(),
                                    "`scope` must be \"file\" or \"workspace\"".into(),
                                ))
                            }
                        }
                    }
                    "strict" => {
                        config.strict = match value.kind() {
                            "boolean_literal" => value.utf8_text(src).unwrap_or("") == "true",
                            _ => {
                                return Err(err(
                                    value.start_byte(),
                                    "`strict` must be true or false".into(),
                                ))
                            }
                        }
                    }
                    other => {
                        return Err(err(
                            key_node.start_byte(),
                            format!("unknown key `{other}` (expected `scope` or `strict`)"),
                        ))
                    }
                }
            }
        }

        for d in diags
            .iter()
            .filter(|d| matches!(d.severity, DiagnosticSeverity::Warning))
        {
            let (l, c) = pos(d.start_byte);
            config.warnings.push((l, c, d.message.clone()));
        }
        Ok(config)
    }

    /// Read and validate a `.gramrc` file; errors carry its path.
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|e| ConfigError {
            path: Some(path.to_path_buf()),
            line: 1,
            column: 1,
            message: format!("cannot read: {e}"),
        })?;
        Config::parse(&text).map_err(|mut e| {
            e.path = Some(path.to_path_buf());
            e
        })
    }

    /// Find the nearest `.gramrc` in `start` (a directory, or a file's directory) or an ancestor.
    pub fn discover(start: &Path) -> Result<Option<(PathBuf, Config)>, ConfigError> {
        let start = if start.is_dir() {
            start.to_path_buf()
        } else {
            match start.parent() {
                // A bare file name such as `b.gram` has an empty parent: that is the current directory.
                Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => PathBuf::from("."),
            }
        };
        let start = std::fs::canonicalize(&start).unwrap_or(start);
        for dir in start.ancestors() {
            let candidate = dir.join(CONFIG_FILE_NAME);
            if candidate.is_file() {
                let config = Config::load(&candidate)?;
                return Ok(Some((candidate, config)));
            }
        }
        Ok(None)
    }
}

fn key_text(node: Node, src: &[u8]) -> String {
    let t = node.utf8_text(src).unwrap_or("");
    t.trim_matches(|c| c == '"' || c == '`').to_string()
}

/// The value of a string or bare symbol, e.g. `"workspace"` or `workspace`.
fn word(node: Node, src: &[u8]) -> Option<String> {
    match node.kind() {
        "symbol" => node.utf8_text(src).ok().map(str::to_string),
        "string_literal" => node
            .child_by_field_name("content")
            .and_then(|c| c.utf8_text(src).ok())
            .map(str::to_string),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_comment_only_are_defaults() {
        for t in ["", "// nothing\n", "{}"] {
            let c = Config::parse(t).unwrap();
            assert_eq!(c.scope, Scope::File);
            assert!(!c.strict);
        }
    }

    #[test]
    fn reads_scope_and_strict() {
        let c = Config::parse("// c\n{ scope: \"workspace\", strict: true }").unwrap();
        assert_eq!(c.scope, Scope::Workspace);
        assert!(c.strict);
        let c = Config::parse("{ scope: workspace }").unwrap();
        assert_eq!(c.scope, Scope::Workspace);
    }

    #[test]
    fn trailing_comma_is_a_warning_not_fatal() {
        let c = Config::parse("{ strict: true, }").unwrap();
        assert!(c.strict);
        assert_eq!(c.warnings.len(), 1);
    }

    #[test]
    fn fatal_cases() {
        for t in [
            "{ nope: 1 }",
            "{ scope: \"nowhere\" }",
            "{ scope: 1 }",
            "{ strict: \"yes\" }",
            "{ strict: true, strict: false }",
            "{ strict: true\n",
            "{ strict: true }\n(a)\n",
            "(a)\n",
        ] {
            assert!(Config::parse(t).is_err(), "should be fatal: {t:?}");
        }
    }

    #[test]
    fn error_reports_position() {
        let e = Config::parse("{ strict: true,\n  nope: 1 }").unwrap_err();
        assert_eq!((e.line, e.column), (2, 3));
        assert!(e.message.contains("unknown key `nope`"));
    }
}
