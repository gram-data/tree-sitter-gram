# Implementation Plan: `.gramrc` and unified name resolution

**Branch**: `feat/trailing-comma` (carries spec 011; trailing commas are already implemented here) | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/011-gramrc-and-name-resolution/spec.md`

## Summary

Replace three independent implementations of "what defines a name" (`elements.rs`, `top_level.rs`, `symbols.rs`) with one pure function of a file's syntax tree, `names::resolve`. Everything else consumes its output: the duplicate and unresolved-reference diagnostics, the LSP symbol index, and the cross-file composite used by workspace scope. Policy comes from a `.gramrc` file (one top-level record: `scope`, `strict`), loaded by a small strict loader that both `gram lint` and `gram-lsp` use. No grammar change is needed: a `.gramrc` is an ordinary gram file whose only content is the root record.

## Technical Context

**Language/Version**: Rust 2021, workspace 0.7.x
**Primary Dependencies**: tree-sitter (existing), walkdir (existing), clap (existing), serde_json (existing). No new dependencies.
**Storage**: N/A. `.gramrc` is read from disk, never written.
**Testing**: `cargo test --workspace` (unit tests in the new modules, CLI integration tests in `tools/gram/tests/`, LSP protocol tests in `tools/lsp/tests/stdio.rs`); `tree-sitter test` unchanged because there is no grammar change.
**Target Platform**: macOS, Linux, Windows (path ordering must not depend on the OS: see research R5)
**Project Type**: Rust workspace: library `gram-data` (`tools/gram`), `gram-lsp` (`tools/lsp`), shared `gram-diagnostics`
**Performance Goals**: Resolution is one tree walk per file plus a hash map; workspace mode is linear in total occurrences. No target beyond "no visible slowdown on a directory of a few thousand patterns".
**Constraints**: `LintOptions { strict }` struct literals in downstream code must keep compiling (FR-021), so that struct gains no fields. Diagnostics keep the existing JSON schema (`schema_version` 1); only new `rule` codes appear.
**Scale/Scope**: ~500 lines new (`names.rs`, `config.rs`, `workspace.rs`), ~250 lines deleted (`elements.rs`, `top_level.rs`, most of `symbols.rs`).

## Constitution Check

*Gate evaluated against `.specify/memory/constitution.md` v1.1.0.*

**I. Grammar Expressiveness and Clarity**: not triggered. No change to `grammar.js`.

**II. Comprehensive and Illustrative Testing**:
- [x] Every spec scenario (US1 1-9, US2, US3) becomes a named test; see [quickstart.md](quickstart.md).
- [x] Negative cases: unknown `.gramrc` key, wrong type, duplicate key, syntax error, second qualified occurrence.
- [x] `.gramrc` fixtures live under `tools/gram/tests/fixtures/`.
- [x] LSP behavior covered by extending `tools/lsp/tests/stdio.rs`.

**III. Minimal Binding Examples**: not triggered. AST is unchanged.

**IV. Documentation and Skill Bundle Maintenance**: triggered. New behavior, a config file, two diagnostic codes and a changed default for the LSP.
- [ ] `skills/gram/SKILL.md` (embedded in `tools/gram/src/skill/mod.rs`): `.gramrc`, scope, `unresolved-reference`, directory-vs-files rule. The constitution names `tools/gram/skill/gram.md`; that path no longer exists, the bundle is `skills/gram/SKILL.md`. Amend the constitution text in the same release.
- [ ] `docs/gram-reference.md`: name-resolution rules and `.gramrc` section.
- [ ] `specs/011-.../quickstart.md` and `contracts/`.
- [ ] Skill frontmatter version in sync with `CARGO_PKG_VERSION` at release.

**Result**: PASS. The only deviation is the stale skill path in the constitution, fixed as above, not a violation.

## Project Structure

### Documentation (this feature)

```text
specs/011-gramrc-and-name-resolution/
├── spec.md
├── plan.md              # this file
├── research.md          # decisions R1-R8
├── data-model.md        # Occurrence, Resolution, Config, Workspace
├── quickstart.md        # runnable validation scenarios
├── contracts/
│   ├── gramrc.md        # .gramrc file format
│   ├── diagnostics.md   # new/changed diagnostic codes and messages
│   └── library-api.md   # public Rust API additions
└── tasks.md             # produced by /speckit-tasks
```

### Source Code

```text
tools/gram/src/
├── names.rs             # NEW  the resolver: tree -> Resolution
├── config.rs            # NEW  .gramrc discovery, parse, validate
├── workspace.rs         # NEW  compose several files' Resolutions in workspace scope
├── elements.rs          # DELETE  superseded by names.rs
├── top_level.rs         # DELETE  superseded by names.rs
├── symbols.rs           # SLIM    SymbolIndex built from a Resolution; same public API
├── analyze.rs           # CHANGE  call names::resolve; emit duplicate/unresolved diagnostics
├── lint.rs              # CHANGE  group inputs (composite vs files), load config, apply strict
└── lib.rs               # CHANGE  LintOptions Default/builder; export Config, Scope

tools/lsp/src/lsp.rs     # CHANGE  read config per workspace root; scope-gated cross-file index
tools/gram/tests/        # cli_gramrc.rs (NEW), cli_workspace.rs (NEW), cli_check.rs (extend)
tools/gram/tests/fixtures/gramrc/   # NEW  fixture trees
tools/lsp/tests/stdio.rs # extend
```

**Structure Decision**: keep the existing three-crate layout. The resolver, loader and composite are all pure and live in `gram-data` so the LSP reuses them. `gram-diagnostics` is unchanged: new diagnostics use its existing `rule`, `code` and `help` fields.

## Design

### D1. One resolver (`names.rs`)

`resolve(tree, source) -> Resolution` walks the tree once and records an `Occurrence` for each of these, in source order:

| Syntax | Occurrence |
|---|---|
| `node_pattern` with identifier | `delimited`, qualified iff labels or record |
| `subject_pattern` with identifier | `delimited`, qualified iff labels, record or `elements` |
| arrow subject (`-[r ...]->`) with identifier | `delimited`, qualified iff labels or record |
| `identified_annotation` with identifier | `delimited`, qualified iff labels |
| `pattern_reference` | **reference** (never delimited, never qualified) |

Anonymous patterns have no identifier and are skipped (FR-008). Names are decoded once (R1) so every later comparison is on `String`.

From the occurrences it derives, per name:
1. `definition` = first qualified occurrence, else first delimited occurrence, else none (R3).
2. Every other occurrence is a reference to it.
3. Errors: each further qualified occurrence after the first.
4. Unresolved: every `pattern_reference` whose name has no definition.

It returns spans as byte ranges; conversion to line and column stays in `analyze::to_public` (FR-009).

### D2. Diagnostics

- Duplicate: code stays `duplicate-element` (FR-006, so existing suppressions and docs keep working). The message gains the first definition's line and column, and, in workspace scope, its file.
- New: `unresolved-reference`, warning (FR-023).
- Resolution runs on whatever parsed, as the current checks do. Error nodes contribute no occurrences.

### D3. `.gramrc` (`config.rs`)

`Config::discover(start_dir) -> Result<Option<(PathBuf, Config)>, ConfigError>` walks ancestors and takes the first `.gramrc`. `Config::parse(text)`:
1. Parse with the existing parser. Any error node is a `ConfigError` (syntax error is fatal, FR-012).
2. Require the tree to be only a root record: no top-level patterns.
3. Walk the record's properties: reject duplicate keys, unknown keys, and wrong types or values.
4. Run the existing record-key and trailing-comma checks, but keep only **errors** as fatal (FR-013). Warnings are returned to the caller to print, not to fail on.

The loader never consults a config, so it cannot be circular.

### D4. Scope and grouping (`lint.rs`, `workspace.rs`)

Inputs are grouped before linting:
- A **directory argument** is one composite: its governing config decides scope. In `file` scope each file is still resolved alone; in `workspace` scope the directory's files are resolved together (D5).
- **Individually listed files** are independent, each with its own nearest config (FR-019).
- `-e` and stdin have no path, so they ignore any `.gramrc`, are always file scope, and use only the `--strict` flag.
- `strict` = config value OR the `--strict` flag (FR-014; there is no `--no-strict`).

### D5. Workspace composition (`workspace.rs`)

`Workspace::resolve(files: &[(RelPath, Resolution)]) -> HashMap<RelPath, Vec<Diagnostic>>`. Files are sorted bytewise by relative path with `/` separators (FR-017). Occurrences are merged in that order and the same definition rule applies, so one implementation decides "what defines a name" (SC-004). Per-file diagnostics are returned so the CLI can print them under the right file.

### D6. LSP

- On `initialize`, find the config for each workspace folder; on `.gramrc` save, reload and republish.
- `file` scope (default): diagnostics, goto-definition and references use only the open document. This removes the current default cross-file behavior, which is a deliberate change (FR-022).
- `workspace` scope: the LSP builds a `Workspace` from the indexed files, replacing the unordered `HashMap` iteration in `global_definition`.
- A `.gramrc` that fails to load is surfaced as an error diagnostic on the `.gramrc` document and an LSP `window/showMessage`; the server keeps running with default policy.
- The stale comment and input in the goto-definition test change in the same step, since a bare `(a)` is now a definition.

### D7. Compatibility (FR-021, FR-022)

Adding a field to `LintOptions` would break callers that build it with a struct literal, so it is **not** changed: `LintOptions { strict }` and `lint_source` / `lint_file` keep their signatures and stay per-file. Scope and config are new API alongside it: `Config` (with `Default`), `Scope`, `lint_workspace(files, &Config)`, and `Config::discover`. See [contracts/library-api.md](contracts/library-api.md). Release notes list: stricter duplicate scope (whole file, relationships, arrow subjects, annotations, normalized names), the `unresolved-reference` warning, and the LSP no longer resolving across files by default.

## Implementation Order

Each step leaves the tree green and is independently committable.

1. **Resolver** (`names.rs`) with unit tests for US1 scenarios 1-9 and the spec's edge cases. Not yet wired.
2. **Wire into analysis**: `analyze.rs` uses it; delete `elements.rs`, `top_level.rs`; port their existing tests. `cli_check` tests updated where they encode the old scope.
3. **`unresolved-reference`** diagnostic and tests.
4. **Slim `symbols.rs`** onto the resolver; LSP tests pass unchanged except the stale goto-definition input.
5. **`config.rs`** and fixtures: US2 scenarios.
6. **CLI grouping and `strict`**: directory vs files, config discovery, flag override, `.gramrc` skipped in walks.
7. **`workspace.rs`** and CLI workspace scope: US3.
8. **LSP scope gating** and config reload.
9. **Docs, skill bundle, constitution path fix, release notes.** One combined release, folding in trailing commas.

Steps 1-4 deliver US1 and could ship alone; 5-7 deliver US2 and US3; 8 depends on 5 and 7.

## Risks

- **Behavior change for existing users**: files that passed before may now fail (cross-list duplicates, relationship names, unresolved references). Mitigation: release note, and `unresolved-reference` is a warning.
- **Unresolved warnings in file scope** will fire on files that deliberately reference siblings. Mitigation: `scope: workspace`; the decision is the user's (spec FR-023).
- **Ordering on case-insensitive filesystems**: bytewise sort of relative paths is independent of the OS, but two paths differing only in case collide on macOS and Windows. Not handled; out of scope.
- **Annotation semantics** (`@@x` as a definition) have thin existing test coverage; step 1 adds it.

## Complexity Tracking

No constitution violations to justify.
