# Contract: `.gramrc`

A gram file consisting only of a root record. Comments allowed.

```gram
// .gramrc
{ scope: "workspace", strict: true }
```

| Key | Type | Values | Default |
|---|---|---|---|
| `scope` | string or symbol | `"file"` / `file`, `"workspace"` / `workspace` | `file` |
| `strict` | boolean | `true`, `false` | `false` |

Fatal (exit code 2 for the CLI, error diagnostic for the LSP): syntax error, any top-level pattern after the record, unknown key, duplicate key, wrong type or value.
Not fatal: lint warnings such as `trailing-comma`; they are reported.

Discovery: the nearest `.gramrc` in the directory of the input or any ancestor. No merging.
Precedence for strictness: CLI flag, then `.gramrc`, then default.
Governs: a directory argument as one composite; an individually listed file independently; the LSP workspace folder.
Never linted as data by a directory walk; always linted when named explicitly.
