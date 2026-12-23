//! Name resolution for one gram file.
//!
//! gram has one element type, the pattern; nodes, subject patterns, arrow subjects and
//! `@@` identities are syntax over it, so every name lives in one space per file.
//!
//! * A **delimited** occurrence (`(a)`, `[a]`, `-[a]->`, `@@a`) can define a name.
//! * A **qualified** occurrence also has labels, a record, or (for `[a | ...]`) an element list.
//! * A bare identifier inside an element list (`[s | a]`) is a **reference** and never defines.
//!
//! The definition of a name is its first qualified occurrence, else its first delimited one.
//! A second qualified occurrence is a duplicate. A reference to a name with no definition is
//! unresolved. Anonymous patterns have no identifier and are not indexed.

use std::collections::HashMap;

use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Node,
    Subject,
    ArrowSubject,
    Annotation,
    Reference,
}

#[derive(Debug, Clone)]
pub struct Occurrence {
    /// Decoded name: `a`, `` `a` `` and (for integers) `1` / `` `1` `` compare equal.
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub form: Form,
    pub qualified: bool,
}

impl Occurrence {
    pub fn delimited(&self) -> bool {
        self.form != Form::Reference
    }
}

#[derive(Debug, Default, Clone)]
pub struct Resolution {
    /// Every occurrence, in source order.
    pub occurrences: Vec<Occurrence>,
    /// name -> index of its defining occurrence.
    pub definitions: HashMap<String, usize>,
    /// (index of duplicate qualified occurrence, index of the definition it repeats).
    pub duplicates: Vec<(usize, usize)>,
    /// Indices of references whose name has no definition.
    pub unresolved: Vec<usize>,
}

impl Resolution {
    pub fn definition_of(&self, name: &str) -> Option<&Occurrence> {
        self.definitions.get(name).map(|&i| &self.occurrences[i])
    }
}

pub fn resolve(root: Node, source: &[u8]) -> Resolution {
    let mut occurrences = Vec::new();
    collect(root, source, &mut occurrences);
    let refs: Vec<&Occurrence> = occurrences.iter().collect();
    let Assignment {
        definitions,
        duplicates,
        unresolved,
    } = assign(&refs);
    Resolution {
        occurrences,
        definitions,
        duplicates,
        unresolved,
    }
}

/// Outcome of applying the definition rule to an ordered run of occurrences.
/// Indices refer to positions in the slice given to [`assign`].
#[derive(Debug, Default)]
pub struct Assignment {
    pub definitions: HashMap<String, usize>,
    pub duplicates: Vec<(usize, usize)>,
    pub unresolved: Vec<usize>,
}

/// The one implementation of "what defines a name": first qualified occurrence, else first
/// delimited one; later qualified occurrences are duplicates; references to undefined names are
/// unresolved. Used for a single file and, with files concatenated in order, for a workspace.
pub fn assign(occurrences: &[&Occurrence]) -> Assignment {
    let mut first_qualified: HashMap<&str, usize> = HashMap::new();
    let mut first_delimited: HashMap<&str, usize> = HashMap::new();
    for (i, o) in occurrences.iter().enumerate() {
        if o.qualified {
            first_qualified.entry(&o.name).or_insert(i);
        }
        if o.delimited() {
            first_delimited.entry(&o.name).or_insert(i);
        }
    }
    let mut definitions = HashMap::new();
    for (name, &i) in &first_delimited {
        definitions.insert(
            (*name).to_string(),
            first_qualified.get(name).copied().unwrap_or(i),
        );
    }
    let mut duplicates = Vec::new();
    let mut unresolved = Vec::new();
    for (i, o) in occurrences.iter().enumerate() {
        if o.qualified {
            let def = first_qualified[o.name.as_str()];
            if def != i {
                duplicates.push((i, def));
            }
        } else if o.form == Form::Reference && !definitions.contains_key(&o.name) {
            unresolved.push(i);
        }
    }
    Assignment {
        definitions,
        duplicates,
        unresolved,
    }
}

/// Occurrences of one file, without applying the definition rule (used by workspace scope).
pub fn occurrences(root: Node, source: &[u8]) -> Vec<Occurrence> {
    let mut out = Vec::new();
    collect(root, source, &mut out);
    out
}

fn collect(node: Node, source: &[u8], out: &mut Vec<Occurrence>) {
    if let Some(id) = node.child_by_field_name("identifier") {
        let form = match node.kind() {
            "node_pattern" => Some(Form::Node),
            "subject_pattern" => Some(Form::Subject),
            "identified_annotation" => Some(Form::Annotation),
            "pattern_reference" => Some(Form::Reference),
            "undirected_arrow" | "left_arrow" | "right_arrow" | "bidirectional_arrow" => {
                Some(Form::ArrowSubject)
            }
            _ => None,
        };
        if let (Some(form), Some(name)) = (form, decode_identifier(id, source)) {
            let qualified = form != Form::Reference
                && (node.child_by_field_name("labels").is_some()
                    || node.child_by_field_name("record").is_some()
                    || (form == Form::Subject && node.child_by_field_name("elements").is_some()));
            out.push(Occurrence {
                name,
                start: id.start_byte(),
                end: id.end_byte(),
                form,
                qualified,
            });
        }
    }
    let mut c = node.walk();
    for child in node.children(&mut c) {
        collect(child, source, out);
    }
}

/// Decode an identifier node (`symbol`, `integer` or backtick `quoted_name`) to its string value.
pub(crate) fn decode_identifier(id: Node, source: &[u8]) -> Option<String> {
    let text = id.utf8_text(source).ok()?;
    if id.kind() != "quoted_name" {
        return (!text.is_empty()).then(|| text.to_string());
    }
    let inner = text.strip_prefix('`')?.strip_suffix('`')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other), // `\``, `\/`, `\\`
            None => out.push('\\'),
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res(src: &str) -> Resolution {
        let tree = crate::parse::parse(src);
        resolve(tree.root_node(), src.as_bytes())
    }

    fn def_start(r: &Resolution, name: &str) -> usize {
        r.definition_of(name).unwrap().start
    }

    #[test]
    fn first_delimited_defines_when_none_qualified() {
        let src = "(a)\n(b)-->(a)\n";
        let r = res(src);
        assert_eq!(def_start(&r, "a"), 1);
        assert!(r.duplicates.is_empty());
    }

    #[test]
    fn qualified_beats_earlier_delimited() {
        let src = "(a)\n(a:Person)\n(a)\n";
        let r = res(src);
        assert_eq!(def_start(&r, "a"), src.find("(a:").unwrap() + 1);
        assert!(r.duplicates.is_empty());
    }

    #[test]
    fn second_qualified_is_duplicate() {
        let r = res("(a:Person)\n(a:Employee)\n");
        assert_eq!(r.duplicates.len(), 1);
    }

    #[test]
    fn duplicate_across_nesting() {
        let r = res("(a:Person)\n[s | (a:Employee)]\n");
        assert_eq!(r.duplicates.len(), 1);
    }

    #[test]
    fn pattern_reference_is_unresolved_without_definition() {
        let r = res("[g | a]\n");
        assert_eq!(r.unresolved.len(), 1);
        assert!(r.definitions.contains_key("g"));
        assert!(!r.definitions.contains_key("a"));
    }

    #[test]
    fn pattern_reference_resolved_by_any_delimited_occurrence() {
        let r = res("[g | a]\n(a)\n");
        assert!(r.unresolved.is_empty());
    }

    #[test]
    fn quoted_and_integer_names_normalise() {
        let r = res("(a:Person)\n(`a`)-->(b)\n(1:X)\n(`1`:Y)\n");
        assert_eq!(r.duplicates.len(), 1, "(1) and (`1`) are the same name");
        assert_eq!(r.definitions.get("a").copied(), Some(0));
        assert_eq!(r.occurrences.iter().filter(|o| o.name == "a").count(), 2);
    }

    #[test]
    fn anonymous_patterns_are_not_indexed() {
        let r = res("()\n()\n[]\n-->\n");
        assert!(r.occurrences.is_empty());
        assert!(r.duplicates.is_empty());
    }

    #[test]
    fn relationship_names_share_the_space() {
        let r = res("(a)-[r:KNOWS]->(b)\n(c)-[r:LIKES]->(d)\n");
        assert_eq!(r.duplicates.len(), 1);
        let r = res("(r:Thing)\n(a)-[r:KNOWS]->(b)\n");
        assert_eq!(r.duplicates.len(), 1);
    }

    #[test]
    fn bare_arrow_subject_is_a_delimited_definition() {
        let r = res("(a)-[r]->(b)\n[s | r]\n");
        assert!(r.unresolved.is_empty());
        assert_eq!(r.definition_of("r").unwrap().form, Form::ArrowSubject);
    }

    #[test]
    fn annotation_identity_is_in_the_space() {
        let r = res("@@x (a)\n(x:Person)\n");
        // `@@x` has no labels, so it is delimited; the later qualified `(x:Person)` defines.
        assert_eq!(r.duplicates.len(), 0);
        assert_eq!(r.definition_of("x").unwrap().form, Form::Node);
        let r = res("@@x:L (a)\n(x:Person)\n");
        assert_eq!(r.duplicates.len(), 1);
    }

    #[test]
    fn element_list_qualifies_a_subject_pattern() {
        let r = res("[a | (b), (c)]\n[a | (d)]\n");
        assert_eq!(r.duplicates.len(), 1);
        let r = res("[a]\n[a]\n");
        assert!(r.duplicates.is_empty());
        assert_eq!(r.definition_of("a").unwrap().start, 1);
    }

    #[test]
    fn empty_file_is_valid() {
        let r = res("");
        assert!(r.occurrences.is_empty());
    }

    #[test]
    fn backtick_escapes_decode() {
        let r = res("(`a\\`b`:X)\n(`a`b`:Y)\n");
        // second is a syntax error shape; only check the first decodes with the backtick
        assert!(r.definitions.contains_key("a`b"));
    }
}
