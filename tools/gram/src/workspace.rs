//! Workspace scope: resolve names across several files as one composite.
//!
//! Files are ordered by relative path (bytewise, `/` separators), occurrences are concatenated in
//! that order, and the same rule as for a single file ([`names::assign`]) decides definitions, so
//! "what defines a name" has one implementation.

use crate::analyze::{self, Diagnostic};
use crate::names;
use crate::utf16;

/// Analyze `files` (`(relative_path, source)`) together. Returns one diagnostics list per input
/// file, in input order, each sorted by position.
pub(crate) fn analyze_workspace(files: &[(String, String)]) -> Vec<Vec<Diagnostic>> {
    let mut per_file: Vec<(Vec<names::Occurrence>, Vec<Diagnostic>)> = files
        .iter()
        .map(|(_, src)| {
            let (tree, diags) = analyze::analyze_without_names(src);
            (names::occurrences(tree.root_node(), src.as_bytes()), diags)
        })
        .collect();

    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by(|&a, &b| files[a].0.as_bytes().cmp(files[b].0.as_bytes()));

    // Flatten in sorted-file order, remembering where each occurrence came from.
    let mut flat: Vec<&names::Occurrence> = Vec::new();
    let mut origin: Vec<usize> = Vec::new();
    for &f in &order {
        for o in &per_file[f].0 {
            flat.push(o);
            origin.push(f);
        }
    }
    let assignment = names::assign(&flat);

    let locate = |i: usize| -> String {
        let (file, src) = (&files[origin[i]].0, &files[origin[i]].1);
        let ((l, c), _) = utf16::byte_range_to_lsp_range(src, flat[i].start, flat[i].start);
        format!("{file}:{}:{}", l + 1, c + 1)
    };
    let mut extra: Vec<(usize, Diagnostic)> = Vec::new();
    for &(dup, first) in &assignment.duplicates {
        extra.push((
            origin[dup],
            analyze::duplicate_diagnostic(flat[dup], &locate(first)),
        ));
    }
    for &i in &assignment.unresolved {
        extra.push((origin[i], analyze::unresolved_diagnostic(flat[i])));
    }
    drop(flat);

    let mut out: Vec<Vec<Diagnostic>> = per_file.drain(..).map(|(_, d)| d).collect();
    for (file, d) in extra {
        out[file].push(d);
    }
    for d in &mut out {
        d.sort_by_key(|d| (d.start_byte, d.end_byte));
    }
    out
}
