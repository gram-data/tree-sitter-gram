# Tasks: `.gramrc` and unified name resolution

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)
**Tests**: included. The spec's scenarios are the acceptance criteria and each becomes a named test.
**Paths**: `T=tools/gram`, `L=tools/lsp`.

## Phase 1: Setup

- [ ] T001 Commit the current uncommitted state on `feat/trailing-comma` (trailing commas, gram-lsp tests, spec 011) only when the user asks; until then continue on the working tree
- [x] T002 Verify baseline is green: `cargo test --workspace` and `tree-sitter test` (record counts in the PR description)

## Phase 2: Foundational

- [x] T003 Check how `quoted_name` bodies encode escapes in `grammar.js` and `src/scanner.c`, and note the result in `research.md` R1
- [x] T004 Add `names.rs` skeleton to `tools/gram/src/names.rs` with `Occurrence`, `Form`, `Resolution` per `data-model.md`, and `mod names;` in `tools/gram/src/lib.rs` and `tools/gram/src/main.rs`

## Phase 3: User Story 1 - one consistent resolver (P1)

**Goal**: one pure per-file resolver; linter and LSP agree. **Independent test**: US1 scenarios 1-9 pass as unit tests, `gram lint` and the LSP report the same definitions.

- [x] T005 [US1] Implement identifier decoding (symbol, integer, backtick `quoted_name`) in `tools/gram/src/names.rs` so `(1)` equals `` (`1`) `` and `a` equals `` `a` ``
- [x] T006 [US1] Implement the occurrence walk for `node_pattern`, `subject_pattern` (qualified iff labels, record or element list), arrow subjects (labels or record), `identified_annotation`, and `pattern_reference`; skip anonymous patterns, in `tools/gram/src/names.rs`
- [x] T007 [US1] Implement definition selection ("first qualified, else first delimited"), duplicates (second and later qualified), and unresolved references in `tools/gram/src/names.rs`
- [x] T008 [US1] Unit tests for spec US1 scenarios 1-9 and the edge cases (empty file, nested before qualified, backtick names, anonymous `()`) in `tools/gram/src/names.rs` `#[cfg(test)]`
- [x] T009 [US1] Switch `tools/gram/src/analyze.rs` to `names::resolve`: emit `duplicate-element` (message with first definition line and column) and `unresolved-reference` (warning), per `contracts/diagnostics.md`
- [x] T010 [US1] Delete `tools/gram/src/elements.rs` and `tools/gram/src/top_level.rs` and their `mod` lines; port any still-valid tests into `names.rs`
- [x] T011 [US1] Update `tools/gram/tests/cli_check.rs`: fix tests encoding the old duplicate scope; add CLI tests for whole-file duplicates, relationship-name duplicates, `@@` duplicates, normalized names, and `unresolved-reference` with and without `--strict`
- [x] T012 [US1] Rebuild `tools/gram/src/symbols.rs` `SymbolIndex` on `Resolution` keeping its public methods; a bare `(a)` is now a definition
- [x] T013 [US1] Update `tools/lsp/tests/stdio.rs` goto-definition test: bare `(a)` input and a corrected comment; add a test that the LSP publishes `unresolved-reference` and the new `duplicate-element`
- [x] T014 [US1] Run `cargo test --workspace`; fix fallout

**Checkpoint**: US1 is shippable alone.

## Phase 4: User Story 2 - `.gramrc` (P1)

**Goal**: strict, exclusive config file. **Independent test**: every US2 scenario passes as a CLI integration test.

- [x] T015 [US2] Implement `Config`, `Scope`, `ConfigError` and `Config::parse` in `tools/gram/src/config.rs`: root record only, keys `scope` (`file`/`workspace`, string or symbol) and `strict` (boolean); unknown key, duplicate key, wrong type or value, top-level pattern, or syntax error is fatal; lint warnings returned, not fatal
- [x] T016 [US2] Implement `Config::discover` (nearest ancestor, no merging) in `tools/gram/src/config.rs`
- [x] T017 [US2] Export `Config`, `Scope` from `tools/gram/src/lib.rs` and register the module
- [x] T018 [P] [US2] Unit tests for `Config::parse` and `discover` (valid, `{}`, comments, trailing comma warning not fatal, each fatal case) in `tools/gram/src/config.rs`
- [x] T019 [US2] Wire config into `tools/gram/src/lint.rs`: discover per directory argument and per listed file, apply `strict` with the CLI flag overriding, exit code 2 on a fatal config
- [x] T020 [US2] Fixtures under `tools/gram/tests/fixtures/gramrc/` and CLI tests in `tools/gram/tests/cli_gramrc.rs` for US2 scenarios, including: `.gramrc` skipped by directory walks, explicit `.gramrc` linted, nearest-ancestor wins
- [x] T021 [US2] Print config warnings (not failures) with the `.gramrc` path

## Phase 5: User Story 3 - workspace scope (P2)

**Goal**: opt-in cross-file resolution, deterministic. **Independent test**: US3 scenarios; the same fixtures differ between scopes exactly as stated.

- [x] T022 [US3] Implement `tools/gram/src/workspace.rs`: order files by relative path (bytewise, `/` separators), merge occurrences, apply the same definition rule, return per-file diagnostics (cross-file duplicates reported on the later file with the first definition's path)
- [x] T023 [US3] Add `lint_workspace` to `lint` in `tools/gram/src/lib.rs` per `contracts/library-api.md`
- [x] T024 [US3] In `tools/gram/src/lint.rs`, resolve a directory argument as a composite when its config says `scope: workspace`; individually listed files stay independent
- [x] T025 [US3] CLI tests in `tools/gram/tests/cli_workspace.rs`: cross-file reference resolves, cross-file duplicate error, bare `(a)` in two files defines in the first-sorted file, listed files independent, file scope unchanged
- [x] T026 [US3] LSP: read the config for the workspace folder on `initialize`, reload on `.gramrc` save, gate cross-file goto/references on `scope: workspace`, use `Workspace` instead of `HashMap` iteration in `tools/lsp/src/lsp.rs`; surface a bad `.gramrc` as an error and keep default policy
- [x] T027 [US3] LSP tests in `tools/lsp/tests/stdio.rs`: file scope is file-local; workspace scope resolves across files; bad `.gramrc` reported

## Phase 6: User Story 4 - trailing commas (P3)

- [x] T028 [US4] Already implemented on this branch (grammar, `trailing_commas.rs`, tests, docs). Confirm `tree-sitter test` and the three `cli_check` trailing-comma tests still pass after T009

## Phase 7: Polish and release

- [x] T029 [P] Document name resolution and `.gramrc` in `docs/gram-reference.md`
- [x] T030 [P] Update `skills/gram/SKILL.md`: `.gramrc`, scope, `unresolved-reference`, directory-vs-files rule (constitution IV)
- [x] T031 [P] Fix the stale skill path in `.specify/memory/constitution.md` principle IV (`tools/gram/skill/gram.md` to `skills/gram/SKILL.md`) and bump its version
- [x] T032 Run every scenario in `quickstart.md` and fix discrepancies
- [x] T033 Release notes (release-notes.md) listing the FR-022 behavior changes; release itself: run `./scripts/prepare-release.sh` only when the user asks to release

## Dependencies

- T003, T004 before everything in US1.
- US1 (T005-T014) before US2 and US3 only for T019, T024 (they consume `Resolution` through `analyze`/`lint`); T015-T018 may start in parallel with US1.
- US3 depends on US1 and on US2's `Config` (T015, T016).
- Polish after US3.

## Parallel opportunities

T018 can run beside T019-T020 once T015-T017 exist. T029-T031 are independent files.

## Strategy

MVP is US1 (T001-T014). Then US2, then US3, then polish and one combined release including the trailing-comma work.
