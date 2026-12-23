# Feature Specification: `.gramrc` and per-file name resolution

**Feature Branch**: `011-gramrc-and-name-resolution`
**Created**: 2026-12-23
**Status**: Draft
**Input**: Started from issue #47 (trailing commas). Discussion widened it to: how `gram` decides what a name refers to, when names may resolve across files, and where that policy is configured.

## Background

The grammar parses permissively and the tools apply policy. #47 added one optional trailing comma to records, maps and arrays, and `gram lint` reports it as a `trailing-comma` warning. That work is done and ships in the release that carries this feature.

Three things surfaced while settling the question of what a name refers to:

1. **The rule for "what defines a name" exists twice and disagrees.** `symbols.rs` (used by the LSP) and `elements.rs` / `top_level.rs` (used by `gram lint`) each decide independently. Neither indexes every identity source, and the duplicate check compares names as raw text.
2. **Scope is implicit.** The LSP resolves across every open document and scanned workspace file, while the linter resolves within a list or a file. Nothing says which is intended.
3. **There is nowhere to say which scope applies.** Downstream projects distinguish a directory (one composite structure) from individually listed files (independent data), but only by convention.

### The model

In gram there is one element type: a **pattern**. Nodes, relationships, subject patterns and annotated patterns are syntax over it. Consequences used throughout this spec:

- **One name space.** Every pattern identity lives in one space per file, whatever syntax introduced it.
- **Delimiters make a pattern.** `()`, `(a)`, `[a]` and `-[a]->` are patterns. A bare identifier `a` is only a mention of a pattern and never introduces one. It is valid only as an element of a subject pattern (`[s | a, b]`), where the grammar calls it a `pattern_reference`. It can never become a definition.
- **Qualification.** A pattern is *qualified* if it has labels, a record, or an element list. `(a:Person)`, `(a {n: 1})` and `[a | (b), (c)]` are qualified. `(a)` and `[a]` are not.
- **Anonymous patterns** (`()`, `[]`, `-->`) have no identity. Each is a distinct pattern and none can be referred to.

### Settled decisions

| # | Decision |
|---|---|
| 1 | Name resolution is **per file** by default. Cross-file resolution is opt-in. |
| 2 | A name's **definition** is its first qualified occurrence. If none is qualified, it is the first delimited occurrence. All other occurrences are references. |
| 3 | A **second qualified occurrence** of a name in the same scope is an error. |
| 4 | A bare identifier is **always a reference**. |
| 5 | Names compare by decoded **string value**. Symbols, quoted names and integers are the same space, so `a` ≡ `` `a` `` and `(1)` ≡ `` (`1`) ``. Double quotes are not valid in identifier position. |
| 6 | Policy lives in a **`.gramrc`** file: one top-level record, nearest ancestor wins, no layering. |
| 7 | `.gramrc` is **strict and exclusive**: unknown keys are fatal and nothing in it affects how it is itself read. |
| 8 | In **workspace** scope, one definition per name across the directory, with files ordered by relative path. |
| 9 | Explicitly listed paths are **always linted**, even `.gramrc` or a non-gram file. |

---

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One consistent answer to "what does this name refer to?" (Priority: P1)

A gram author runs `gram lint` and opens the same file in an editor. Both agree on which occurrence defines each name, which are references, and which are errors.

**Why this priority**: Everything else (config, workspace scope) builds on a single resolver. Today the linter and the LSP can disagree.

**Independent Test**: Resolve a set of fixture files and assert the definitions, references and errors. Run the same fixtures through `gram lint` and the LSP and compare.

**Acceptance Scenarios**:

1. **Given** `(a)\n(b)-->(a)`, **When** resolved, **Then** the first `(a)` is the definition of `a` and the second is a reference.
2. **Given** `(a)\n(a:Person)\n(a)`, **When** resolved, **Then** the second occurrence is the definition and the first and third are references.
3. **Given** `(a:Person)\n(a:Employee)`, **When** linted, **Then** the second is reported as an error.
4. **Given** `(a:Person)\n[s | (a:Employee)]`, **When** linted, **Then** the nested occurrence is reported as an error (one name space per file, not per list).
5. **Given** `[g | a]` with no pattern named `a` in the file, **When** resolved, **Then** `a` is an unresolved reference and is reported as a `unresolved-reference` warning at its position.
6. **Given** `(a:Person)\n(`a`)-->(b)`, **When** resolved, **Then** `` (`a`) `` is a reference to the same name `a`.
7. **Given** `()\n()`, **When** resolved, **Then** both are anonymous definitions, neither is indexed, and neither is a duplicate.
8. **Given** `(a)-[r:KNOWS]->(b)\n(c)-[r:LIKES]->(d)`, **When** linted, **Then** the second `r` is reported as an error (relationships introduce names).
9. **Given** `@@x (a)\n(x:Person)`, **When** linted, **Then** `x` has two qualified occurrences and the second is reported.

---

### User Story 2 - Configure policy in `.gramrc` (Priority: P1)

A project owner puts a `.gramrc` at the root of a directory of gram files to say how that directory is checked, and the CLI and the editor both honor it.

**Why this priority**: Without a shared config file, the CLI and the LSP cannot agree on scope or strictness.

**Independent Test**: Place `.gramrc` files with valid, invalid and absent keys in fixture directories and assert what `gram lint` does with each.

**Acceptance Scenarios**:

1. **Given** no `.gramrc` anywhere above the file, **When** it is linted, **Then** scope is `file` and strictness is off.
2. **Given** `.gramrc` containing `{ strict: true }`, **When** a file below it is linted with a warning present, **Then** the exit code is non-zero.
3. **Given** `.gramrc` containing `{ strict: true }` and `--strict` unset, **When** linting, **Then** the file's setting applies. **Given** an explicit CLI strictness flag, **Then** the flag overrides the file.
4. **Given** `.gramrc` containing `{ scop: workspace }`, **When** any lint runs under it, **Then** it fails with a fatal error naming the unknown key, and nothing is linted.
5. **Given** `.gramrc` containing `{ scope: "workspac" }`, **When** any lint runs under it, **Then** it fails with a fatal error naming the invalid value.
6. **Given** `.gramrc` with a syntax error, a duplicate key, or any pattern after the record, **When** any lint runs under it, **Then** it fails with a fatal error.
7. **Given** `.gramrc` containing `{}`, **When** linting, **Then** it is valid and changes nothing.
8. **Given** `.gramrc` containing `{ strict: true, }`, **When** linting, **Then** the file loads and the trailing comma is not fatal. Only errors are fatal.
9. **Given** a nested directory with its own `.gramrc`, **When** a file in it is linted, **Then** only the nearest `.gramrc` applies; parents are not merged.
10. **Given** `gram lint dir/` where `dir/.gramrc` exists, **When** the directory is walked, **Then** `.gramrc` is not linted as data. **Given** `gram lint dir/.gramrc`, **Then** it is linted.

---

### User Story 3 - Opt into cross-file resolution with `scope: workspace` (Priority: P2)

A project treats a directory of gram files as one composite graph. A name used in one file can be defined in another, and the editor follows it across files.

**Why this priority**: It is the opt-in half of the scope decision, and it only matters once the per-file rules and the config exist.

**Independent Test**: Lint and resolve a fixture directory with `scope: workspace` and compare to the same files linted individually.

**Acceptance Scenarios**:

1. **Given** `scope: workspace` and `[g | a]` in `x.gram` with `(a:Person)` in `y.gram`, **When** linted as a directory, **Then** `a` resolves to `y.gram` and nothing is reported for it.
2. **Given** `(a:Person)` in two files, **When** linted as a directory in workspace scope, **Then** the second (by sorted relative path) is an error. **Given** the same files in file scope, **Then** there is no error.
3. **Given** `(a)` bare in `b.gram` and `a.gram`, with no qualified occurrence, **When** resolved in workspace scope, **Then** the definition is in `a.gram`.
4. **Given** `scope: workspace`, **When** the LSP handles goto-definition and find-references, **Then** it resolves across the workspace's `.gram` files. **Given** file scope, **Then** it resolves within the open document only.
5. **Given** several files listed individually on the command line, **When** linted, **Then** they are independent, even if a `.gramrc` with `scope: workspace` sits above them.

---

### User Story 4 - Trailing commas (Priority: P3, already implemented)

Records, maps and arrays accept one optional trailing comma. `gram lint` reports it as a `trailing-comma` warning, which `--strict` makes fatal. `gram-lsp` publishes it as a warning. This story is retained so the release notes and the test inventory stay in one place.

**Acceptance Scenarios**: see the corpus cases in `test/corpus` and the `trailing_comma_*` tests in `tools/gram/tests/cli_check.rs` and `tools/lsp/tests/stdio.rs`.

---

### Edge Cases

- A file is empty: it is valid, with no definitions.
- A name that appears only as a bare reference everywhere (`[s | a]`, no `(a)` or `[a]` anywhere in scope): it cannot be promoted to a definition, so every occurrence is reported as unresolved (FR-023).
- `(a)` appears in a nested pattern before the qualified definition at the top level: the qualified one still wins and the nested one is a reference.
- A backtick-quoted name: names compare by the text between the backticks, so `` `ab` `` and `ab` are the same name, and `` `a b` `` is a name containing a space.
- A document is open in the editor but not saved: resolution uses the editor's text.
- Two `.gramrc` files at different levels disagree: the nearest wins and no merge occurs.
- A path is handed to `gram lint` that is not UTF-8 text: it is a read error with exit code 2, as today.
- A `.gramrc` that is a symlink or unreadable: fatal, with the path in the message.

## Requirements *(mandatory)*

### Functional Requirements

**Name resolution**

- **FR-001**: The tool MUST resolve names with one function of one file's text that returns definitions, references and errors. The linter, the LSP and workspace mode MUST use it.
- **FR-002**: Names MUST share one name space across nodes, relationships (arrow subjects), subject patterns and annotation identifiers (`@@id`).
- **FR-003**: Names MUST compare by decoded string value across symbols, quoted names and integers.
- **FR-004**: A pattern is qualified iff it has labels, a record, or an element list (`[a | ...]`). Delimiters alone make a pattern, not a qualified one. This holds for nodes, subject patterns and arrow subjects alike.
- **FR-005**: The definition of a name MUST be its first qualified occurrence in source order, else its first delimited occurrence.
- **FR-006**: A second qualified occurrence of a name in the same scope MUST be an error. The code MAY remain `duplicate-element`.
- **FR-007**: A bare identifier MUST always be a reference.
- **FR-008**: Anonymous patterns MUST NOT be indexed and MUST NOT be reported as duplicates.
- **FR-009**: Diagnostics MUST report line and column, and MUST name the location of the first definition.
- **FR-023**: A reference (a bare `pattern_reference`) whose name has no definition in scope MUST be reported with code `unresolved-reference`, severity warning, in file scope and in workspace scope alike. A name is resolved if any delimited or qualified occurrence of it exists in scope. In file scope, scope is the file; in workspace scope, it is the workspace. Under `strict`, as with every warning, it makes the run fail.

**`.gramrc`**

- **FR-010**: A `.gramrc` is a gram file whose root record is its only content. Comments are allowed. `{}` is valid.
- **FR-011**: The tool MUST use the nearest `.gramrc` in the directory of the linted file or an ancestor. It MUST NOT merge configs.
- **FR-012**: The recognized keys are `scope` (`file` or `workspace`, default `file`) and `strict` (boolean, default `false`). Any other key, any wrong type or value, any duplicate key, and any syntax error MUST be fatal.
- **FR-013**: Fatal means errors only. Lint warnings in `.gramrc` (for example `trailing-comma`) MUST NOT be fatal. `.gramrc` MUST be read with default rules and MUST NOT depend on its own settings.
- **FR-014**: `--strict` on the command line turns strictness on whatever the file says. There is no `--no-strict`, so the file's `strict: true` cannot be switched off from the CLI.
- **FR-015**: Directory walks MUST NOT treat `.gramrc` as data. Explicitly listed paths MUST always be linted, whatever they are.

**Scope**

- **FR-016**: In file scope, resolution MUST consider only the file itself.
- **FR-017**: In workspace scope, the unit is the directory containing the governing `.gramrc`. Files are ordered by relative path, compared bytewise with `/` separators. The first qualified occurrence in that order is the definition. If none is qualified, the first delimited occurrence is.
- **FR-018**: A second qualified occurrence across files in workspace scope MUST be an error, reported on the later file.
- **FR-019**: A directory argument is one composite and uses its `.gramrc`. Individually listed files MUST be independent.
- **FR-020**: The LSP MUST read the same `.gramrc` and MUST resolve across files only in workspace scope.

**Compatibility**

- **FR-021**: The library API MUST remain constructible by existing callers. New options MUST be added through a `Default` and builder pattern, not by breaking `LintOptions { strict }` literals.
- **FR-022**: The tightened duplicate check and the removal of default cross-file LSP resolution MUST be listed in the release notes.

### Key Entities

- **Pattern**: the one element type. Everything else is syntax for it.
- **Name**: the decoded string identity of a pattern, unique within a scope.
- **Occurrence**: one written mention of a name, with its span, whether it has delimiters, and whether it is qualified.
- **Resolution**: the per-file result, a map from name to definition, plus references and errors.
- **Scope**: `file` or `workspace`. It decides which resolutions are composed.
- **Config (`.gramrc`)**: the validated `scope` and `strict` values for a directory.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every fixture in the User Story 1 scenarios, `gram lint` and the LSP produce identical definitions, references and error positions.
- **SC-002**: Every `.gramrc` scenario in User Story 2 passes as an integration test of the CLI.
- **SC-003**: The same fixture directory linted in file scope and workspace scope differs exactly as User Story 3 states and no more.
- **SC-004**: There is exactly one implementation of "what defines a name" in the workspace. `symbols.rs` and the duplicate checks no longer decide independently.
- **SC-005**: All existing corpus and Rust tests still pass, apart from tests that encode the old duplicate scope, which are updated in the same change.
- **SC-006**: The behavior changes in FR-022 appear in the release notes.

## Assumptions

- Integer identifiers compare as their decimal string, so `(1)` and `` (`1`) `` are the same name.
- File ordering uses relative paths from the `.gramrc` directory, bytewise, so results do not depend on the operating system or locale.
- `scope` and `strict` are the only keys for now. Downstream projects keep their own config files. A reserved namespace can be added if they ask.
- No layering or `extends`.

## Out of Scope

- Downstream profile rules and their config.
- Rename and refactoring support in the LSP.
- Any `.gramrc` key beyond `scope` and `strict`.

## Open Questions

- **Resolved:** an element list counts as qualification, so `[a | (b), (c)]` defines `a`, and a second such `a` is a duplicate.
- **Resolved:** any notation other than a bare reference can define, so `-[r]->` is a delimited definition of `r` like `(r)`, and `-[r:KNOWS]->` is a qualified one.
- **Resolved:** a `pattern_reference` that cannot be promoted to a definition is reported in both file and workspace scope (FR-023). A bare identifier at the top level is a syntax error, not a name-resolution matter.
