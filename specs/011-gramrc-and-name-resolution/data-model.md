# Data Model

## Name
A decoded `String` (see research R1). Equality is string equality.

## Occurrence
One written mention of a name.

| Field | Type | Notes |
|---|---|---|
| `name` | `String` | decoded |
| `span` | `(start_byte, end_byte)` | of the identifier token |
| `form` | `Node \| Subject \| ArrowSubject \| Annotation \| Reference` | syntax that produced it |
| `delimited` | `bool` | false only for `Reference` |
| `qualified` | `bool` | labels, record, or (for `Subject`) an element list; never for `Reference` |

Invariant: `qualified` implies `delimited`.

## Resolution (one file)
Output of `names::resolve`.

| Field | Meaning |
|---|---|
| `occurrences` | all, in source order |
| `definitions` | `name -> index` of its defining occurrence |
| `duplicates` | occurrences that are a second or later qualified occurrence, each with the index of the first |
| `unresolved` | `Reference` occurrences whose name has no definition |

Derived views: references of a name = all occurrences except its definition; used by `SymbolIndex` and the LSP.

## Config
| Field | Type | Default |
|---|---|---|
| `scope` | `Scope::{File, Workspace}` | `File` |
| `strict` | `bool` | `false` |

Plus: `path` of the `.gramrc` it came from, and the `warnings` found while reading it (non-fatal).

Validation: unknown key, duplicate key, wrong type or value, or any syntax error is a `ConfigError` with the position.

## Workspace
Ordered list of `(relative_path, Resolution)` sorted per research R5, producing a combined definition table `name -> (file index, occurrence index)` and per-file diagnostics.

## State transitions
None. All values are immutable results of reading text; the LSP rebuilds the affected `Resolution` on edit and the `Workspace` in workspace scope.
