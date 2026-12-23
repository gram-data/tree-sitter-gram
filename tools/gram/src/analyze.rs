use tree_sitter::{Node, Tree};

use crate::names;
use crate::record_keys;
use crate::tagged_strings;
use crate::trailing_commas;
use crate::utf16;

/// Internal diagnostic with byte offsets; converted to `gram_diagnostics::Diagnostic` by callers.
#[derive(Clone, Debug)]
pub(crate) struct Diagnostic {
    pub start_byte: usize,
    pub end_byte: usize,
    pub message: String,
    pub severity: DiagnosticSeverity,
    pub code: Option<String>,
    pub help: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) enum DiagnosticSeverity {
    Error,
    Warning,
}

pub(crate) fn analyze_source(source: &str) -> (Tree, Vec<Diagnostic>) {
    let (tree, mut diags) = analyze_without_names(source);
    let res = names::resolve(tree.root_node(), source.as_bytes());
    diags.extend(name_diagnostics(source, &res));
    diags.sort_by_key(|d| (d.start_byte, d.end_byte));
    (tree, diags)
}

/// Everything except name resolution; workspace scope supplies its own name diagnostics.
pub(crate) fn analyze_without_names(source: &str) -> (Tree, Vec<Diagnostic>) {
    let tree = crate::parse::parse(source);
    let mut diags = Vec::new();
    collect_syntax_errors(tree.root_node(), source.as_bytes(), &mut diags);
    diags.extend(record_keys::duplicate_key_diagnostics(
        tree.root_node(),
        source.as_bytes(),
    ));
    diags.extend(tagged_strings::tag_gap_diagnostics(
        tree.root_node(),
        source.as_bytes(),
    ));
    diags.extend(trailing_commas::trailing_comma_diagnostics(
        tree.root_node(),
        source.as_bytes(),
    ));
    diags.sort_by_key(|d| (d.start_byte, d.end_byte));
    (tree, diags)
}

/// Duplicate-definition and unresolved-reference diagnostics from a resolved file.
pub(crate) fn name_diagnostics(source: &str, res: &names::Resolution) -> Vec<Diagnostic> {
    let at = |start: usize| {
        let ((l, c), _) = utf16::byte_range_to_lsp_range(source, start, start);
        format!("{}:{}", l + 1, c + 1)
    };
    let mut out = Vec::new();
    for &(dup, first) in &res.duplicates {
        out.push(duplicate_diagnostic(
            &res.occurrences[dup],
            &at(res.occurrences[first].start),
        ));
    }
    for &i in &res.unresolved {
        out.push(unresolved_diagnostic(&res.occurrences[i]));
    }
    out
}

pub(crate) fn duplicate_diagnostic(o: &names::Occurrence, first_at: &str) -> Diagnostic {
    Diagnostic {
        start_byte: o.start,
        end_byte: o.end,
        message: format!(
            "duplicate definition of `{}` (first defined at {first_at})",
            o.name
        ),
        severity: DiagnosticSeverity::Error,
        code: Some("duplicate-element".into()),
        help: Some(
            "a name has one qualified (labelled or record-bearing) definition; refer to it with a bare `(name)` instead"
                .into(),
        ),
    }
}

pub(crate) fn unresolved_diagnostic(o: &names::Occurrence) -> Diagnostic {
    Diagnostic {
        start_byte: o.start,
        end_byte: o.end,
        message: format!(
            "unresolved reference `{}`: no pattern with this name is defined",
            o.name
        ),
        severity: DiagnosticSeverity::Warning,
        code: Some("unresolved-reference".into()),
        help: None,
    }
}

/// Convert `RawDiagnostic` to the public `gram_diagnostics::Diagnostic` using the full source
/// for position conversion.
pub(crate) fn to_public(source: &str, d: &Diagnostic) -> gram_diagnostics::Diagnostic {
    let ((sl, sc), (el, ec)) = utf16::byte_range_to_lsp_range(source, d.start_byte, d.end_byte);
    gram_diagnostics::Diagnostic {
        severity: match d.severity {
            DiagnosticSeverity::Error => gram_diagnostics::Severity::Error,
            DiagnosticSeverity::Warning => gram_diagnostics::Severity::Warning,
        },
        rule: d.code.clone().unwrap_or_default(),
        message: d.message.clone(),
        range: gram_diagnostics::Range {
            start: gram_diagnostics::Position {
                line: sl,
                character: sc,
            },
            end: gram_diagnostics::Position {
                line: el,
                character: ec,
            },
        },
        code: d.code.clone(),
        help: d.help.clone(),
    }
}

fn collect_syntax_errors(node: Node, source: &[u8], out: &mut Vec<Diagnostic>) {
    if node.is_error() {
        let token = node.utf8_text(source).unwrap_or("");
        out.push(Diagnostic {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            message: if token.is_empty() {
                "invalid syntax".into()
            } else {
                format!("unexpected: {token:?}")
            },
            severity: DiagnosticSeverity::Error,
            code: Some("syntax-error".into()),
            help: syntax_error_help(token),
        });
    } else if node.is_missing() {
        out.push(Diagnostic {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            message: format!("expected {}", node.kind()),
            severity: DiagnosticSeverity::Error,
            code: Some("missing-node".into()),
            help: missing_node_help(node.kind()),
        });
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_syntax_errors(child, source, out);
    }
}

fn syntax_error_help(token: &str) -> Option<String> {
    let t = token.trim();
    if t.starts_with('#') {
        Some("\"#\" is not valid in a node pattern; labels use a colon prefix, e.g. (node:Label), not (node#Tag)".into())
    } else if t.chars().next().map_or(false, |c| c.is_ascii_digit()) {
        Some(
            "identifiers must start with a letter or underscore, e.g. use `counter` not `2counter`"
                .into(),
        )
    } else {
        None
    }
}

fn missing_node_help(kind: &str) -> Option<String> {
    match kind {
        ")" => Some("opening \"(\" has no matching \")\"".into()),
        "]" => Some("opening \"[\" has no matching \"]\"".into()),
        _ => None,
    }
}
