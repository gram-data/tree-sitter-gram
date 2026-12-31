# Release notes: stricter comment and tagged-string parsing

Version: **0.9.0** (minor: breaking grammar changes before 1.0).
Previous release: 0.8.0.

## Breaking changes

Some documents that parsed in 0.8.0 are now syntax errors.

### A tagged string's tag must touch the string ([#41])

| No longer parses | Write instead |
|---|---|
| ``md `text` `` (space, line break or comment before the backtick) | ``md`text` `` |
| ` ``` md ` (space or comment between the fence and the tag) | ` ```md ` |
| ` ```md // note ` or ` ```md /** note */ ` (comment on the fence line) | Move the comment above the property, or after the closing fence |
| ` ``` // note ` or ` ``` /** note */ ` (the same, untagged) | As above |

Unchanged: trailing spaces or CRLF on the fence line, comment-like lines inside
a fence, and doc comments after a plain value (`{a: x /** note */}`).

### `/**/` no longer opens a doc comment ([#56])

In 0.8.0, `/**/` followed later by any `*/` was read as one doc comment, so the
elements between them were **silently dropped**. It is now a syntax error where
it stands, and the elements after it still parse. A comment that began `/**/`
and continued, such as `/**/path */`, no longer parses.

If you have documents containing `/**/`, check what was read from them under
0.8.0.

### The `tagged-string-gap` lint rule is removed

The parser rejects the forms it reported, so `gram lint` and `gram-lsp` now
report `syntax-error`. Update anything that filters on the old rule name. Forms
that were only warnings without `--strict` are now errors in every run.

## Upgrading

Run `gram lint` 0.9.0 over existing documents to find affected lines. Tools that
build on the parser need regenerated or upgraded bindings.

## Editors

The Zed extension id is now `gram-data` (was `gram`). If you installed it by
symlink, link it again under the new name.

[#41]: https://github.com/gram-data/tree-sitter-gram/issues/41
[#56]: https://github.com/gram-data/tree-sitter-gram/issues/56
