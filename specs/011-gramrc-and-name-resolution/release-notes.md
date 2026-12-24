# Release notes — name resolution, `.gramrc`, trailing commas

Proposed version: **0.8.0** (minor: grammar addition plus lint behavior changes).
Previous release: 0.7.1.

## Highlights

- **Trailing commas** are now accepted in records, maps and arrays
  (`{a: 1, b: 2,}`, `[1, 2,]`). `gram lint` reports them as a
  `trailing-comma` warning; with `--strict` the run fails.
- **One name-resolution model** shared by `gram lint`, `gram-lsp` and
  workspace mode. A name's definition is its first *qualified* occurrence
  (labels, record, or an element list); if none is qualified, its first
  *delimited* occurrence (`(a)`, `[a]`, `-[a]->`, `@@a`). Bare identifiers in
  an element list (`[s | a, b]`) are references and never define.
  Names compare by decoded value: `(1)` equals `` (`1`) ``.
- **`.gramrc`**: an optional one-record config file selecting
  `scope: file | workspace` and `strict: true | false`. The nearest ancestor
  `.gramrc` wins; there is no layering. It is strict and exclusive: unknown or
  duplicate keys, wrong value types and syntax errors are fatal (exit 2).
- **Workspace scope**: with `scope: workspace`, a directory of gram files is
  resolved as one composite (files ordered bytewise by relative path). The
  language server resolves goto-definition, references and diagnostics across
  those files.

## Behavior changes (may affect existing users)

1. **Stricter `duplicate-element`.** It now covers the whole file and every
   notation: relationships, arrow subjects, `@@` identities and subject
   patterns, with names normalized (`a` equals `` `a` ``). Two qualified
   occurrences of one name are an error; the message names the first
   definition's location. Previously only some top-level forms were checked.
2. **New `unresolved-reference` warning.** A reference with no definition in
   scope (e.g. `[s | a, b]` with no `(b)`) is reported in file and workspace
   scope. Under `--strict` (or `strict: true`) warnings fail the run.
3. **LSP no longer resolves across files by default.** Cross-file
   goto-definition and references now require `scope: workspace` in a
   `.gramrc`; the default is per-file, as for the linter.
4. **`--strict` can only turn strictness on.** It is OR-ed with `strict` from
   `.gramrc`; there is no `--no-strict`.
5. **Bare `(a)` can be a definition.** If no qualified occurrence exists, the
   first `(a)` defines the name, so goto-definition lands there.

## CLI details

- `gram lint <dir>` treats a directory as a composite only when its governing
  `.gramrc` says `scope: workspace`; otherwise each file is linted
  independently, each with its own nearest `.gramrc`.
- Files named on the command line are always independent. `-e` and stdin
  ignore `.gramrc`.
- Directory walks do not lint `.gramrc` as data; naming it explicitly lints it.
- In a workspace, only diagnostics for files under the linted directory are
  reported; a note says how many errors are hidden outside it.
- Warnings inside `.gramrc` (such as a trailing comma) are printed but not fatal.

## Library API

- `gram_data::lint_workspace(&[(String, String)]) -> Vec<Vec<Diagnostic>>`
  (relative path, source) for embedding workspace resolution.
- `gram_data::{Config, ConfigError, Scope}` and `gram_data::names` are public.
- Internal: `elements.rs` and `top_level.rs` were removed; `symbols.rs` is a
  view over `names`.

## Grammar

- `commaSepTrailing` added in `grammar.js`; `docs/gram.ebnf`, `docs/gram.g4`
  and the corpus (235 tests) updated. Parsers must be regenerated.

## Known follow-ups (not in this release)

- Cache config and document texts in the LSP for large workspaces.
- Accept a backticked value for `scope`.
- Skip hidden directories and `.gitignore`d files in workspace scans.

## Docs

`docs/gram-reference.md` §8.1 and new §8.7, and the `skills/gram/SKILL.md`
section "Name resolution and `.gramrc`", describe the above.
