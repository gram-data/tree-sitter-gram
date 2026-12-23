# Research: `.gramrc` and unified name resolution

All spec questions are resolved. These are the implementation decisions that remained.

## R1. Decoding names

- **Decision**: Decode an identifier to a `String` once, at occurrence creation: `symbol` as its text, `integer` as its text, `quoted_name` as the text of its `string_content` child (the text between the backticks). All comparisons are `String` equality.
- **Rationale**: Makes `(1)` ≡ `` (`1`) `` and `a` ≡ `` `a` `` (spec decision 5) fall out of one place. The grammar already aliases the backtick body to `string_content`.
- **Alternatives**: compare node kinds and raw text (rejected: that is today's bug); normalize at query time (rejected: scatters the rule).
- **To verify in step 1**: how `quoted_name` represents escapes, so that decoding matches the lexer. If the body can contain escape sequences, decode them; add a test.

## R2. Where the resolver lives

- **Decision**: new `tools/gram/src/names.rs` in `gram-data`, operating on a `tree_sitter::Tree` and the source bytes. `gram-lsp` already depends on `gram-data`.
- **Rationale**: pure, no I/O, testable with string inputs; matches the existing per-check modules.
- **Alternatives**: a tree-sitter query (`queries/locals.scm`). Rejected: it is already stale relative to the tree shape (see the comment at the top of `symbols.rs`), and the "first qualified else first delimited" rule needs code anyway.

## R3. Definition rule as an algorithm

- **Decision**: single pass collecting occurrences per name in a `HashMap<String, Vec<OccurrenceId>>` plus insertion-ordered output. Definition = first with `qualified`, else first with `delimited`. Errors = occurrences with `qualified` after the first qualified one.
- **Rationale**: the rule is order-dependent but not recursive; no fix-point needed. Source order is the traversal order of a pre-order walk, which tree-sitter children iteration gives.
- **Edge**: a `delimited` occurrence earlier than the qualified one becomes a reference (spec edge case 120); this falls out of the rule.

## R4. Parsing `.gramrc`

- **Decision**: parse with the normal parser; accept a tree whose `gram_pattern` has a `root` record and no other children besides comments; validate keys by walking `record` properties.
- **Rationale**: no grammar change, comments and `{}` work (FR-010), duplicate-key and trailing-comma checks are reusable.
- **Alternatives**: a JSON/TOML sidecar (rejected: user chose a gram record); a dedicated grammar rule (rejected: unnecessary).
- **Value checks**: `scope` must be `file` or `workspace`, written either as a string (`"workspace"`) or a bare symbol (`workspace`); both parse as record values (verified), and gram treats names as strings either way; `strict` must be a boolean literal.

## R5. File ordering in workspace scope

- **Decision**: relative path from the `.gramrc` directory, components joined with `/`, sorted as byte strings.
- **Rationale**: independent of OS, locale and directory-iteration order (FR-017). Current LSP behavior iterates a `HashMap`, so any deterministic order is an improvement.
- **Alternatives**: natural/locale sort (rejected: not reproducible).

## R6. Config discovery

- **Decision**: from the linted file's directory (or the directory argument) walk up to the filesystem root; first `.gramrc` wins; no merging.
- **Rationale**: spec decision 6. Same as `.editorconfig` without `root = true`.
- **Edge**: a path outside any config gets built-in defaults (`scope: file`, `strict: false`).

## R7. Directory walks and `.gramrc`

- **Decision**: no change to the walk's `.gram` extension filter. `.gramrc` has no `.gram` extension (Rust's `Path::extension` returns `None` for a dotfile with no further dot), so it is skipped; explicitly listed paths are read as before.
- **Rationale**: FR-015 already holds; add a test so it keeps holding.

## R8. LSP re-resolution cost

- **Decision**: recompute the open document's `Resolution` on each change (cheap, one tree walk) and the `Workspace` only in workspace scope, from cached per-file `Resolution`s, replacing only the changed file's entry.
- **Alternatives**: incremental updates (rejected: premature).
