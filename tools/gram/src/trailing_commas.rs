//! A comma after the last item of a record, map or array.
//!
//! The grammar accepts one trailing comma so that gram files kept in version
//! control can gain a property with a one-line diff. Whether that is good form
//! is a matter of policy, so it is reported as a warning rather than rejected
//! at parse time; `--strict` turns warnings into a failing exit code.

use tree_sitter::Node;

use crate::analyze::{Diagnostic, DiagnosticSeverity};

pub fn trailing_comma_diagnostics(root: Node, _source: &[u8]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}

fn walk(node: Node, out: &mut Vec<Diagnostic>) {
    if matches!(node.kind(), "record" | "map" | "array") {
        check(node, out);
    }
    let mut c = node.walk();
    for child in node.children(&mut c) {
        walk(child, out);
    }
}

fn check(node: Node, out: &mut Vec<Diagnostic>) {
    let mut c = node.walk();
    // The last child is the closing bracket; skip comments between the comma
    // and the bracket.
    let significant: Vec<Node> = node
        .children(&mut c)
        .filter(|n| !matches!(n.kind(), "comment" | "doc_comment"))
        .collect();
    let before_close = significant.iter().rev().nth(1).copied();
    if let Some(comma) = before_close.filter(|n| n.kind() == ",") {
        out.push(Diagnostic {
            start_byte: comma.start_byte(),
            end_byte: comma.end_byte(),
            message: format!(
                "trailing comma after the last item of {} {}",
                if node.kind() == "array" { "an" } else { "a" },
                node.kind()
            ),
            severity: DiagnosticSeverity::Warning,
            code: Some("trailing-comma".into()),
            help: Some("remove the comma after the last item".into()),
        });
    }
}
