//! Definition / reference index for the LSP. A thin view over [`names::Resolution`], so the
//! linter and the editor agree on what defines a name: its first qualified occurrence, else its
//! first delimited one. Every other occurrence is a reference.

use tree_sitter::Tree;

use crate::names;

#[derive(Debug, Default, Clone)]
pub struct SymbolIndex {
    /// (name, start_byte, end_byte)
    pub defs: Vec<(String, usize, usize)>,
    pub refs: Vec<(String, usize, usize)>,
}

impl SymbolIndex {
    pub fn from_tree(tree: &Tree, source: &[u8]) -> Self {
        let res = names::resolve(tree.root_node(), source);
        let mut idx = SymbolIndex::default();
        for (i, o) in res.occurrences.iter().enumerate() {
            let entry = (o.name.clone(), o.start, o.end);
            if res.definitions.get(&o.name) == Some(&i) {
                idx.defs.push(entry);
            } else {
                idx.refs.push(entry);
            }
        }
        idx
    }

    /// First definition span in this index for `name` (stable file order).
    pub fn first_definition(&self, name: &str) -> Option<(usize, usize)> {
        self.defs
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, s, e)| (*s, *e))
    }

    pub fn all_references(&self, name: &str) -> Vec<(usize, usize)> {
        self.refs
            .iter()
            .filter(|(n, _, _)| n == name)
            .map(|(_, s, e)| (*s, *e))
            .collect()
    }

    pub fn reference_at(&self, byte_offset: usize) -> Option<&str> {
        self.refs
            .iter()
            .find(|(_, s, e)| *s <= byte_offset && byte_offset < *e)
            .map(|(n, _, _)| n.as_str())
    }

    pub fn definition_at(&self, byte_offset: usize) -> Option<&str> {
        self.defs
            .iter()
            .find(|(_, s, e)| *s <= byte_offset && byte_offset < *e)
            .map(|(n, _, _)| n.as_str())
    }
}
