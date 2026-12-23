# Contract: diagnostics

Existing JSON schema (`schema_version` 1) is unchanged. `rule` equals `code`.

| Code | Severity | Position | Message shape |
|---|---|---|---|
| `duplicate-element` | error | the later qualified occurrence | ``duplicate definition of `NAME` (first defined at L:C)``; in workspace scope the first location is ``PATH:L:C`` |
| `unresolved-reference` | warning | the reference identifier | ``unresolved reference `NAME`: no pattern with this name is defined`` |
| `trailing-comma` | warning | the comma | unchanged |

Changes to `duplicate-element`: scope is the whole file (was one list, or the top level); covers arrow subjects and `@@` identities; names compare decoded; positions are line and column (the message no longer prints byte offsets).

`strict` (CLI or `.gramrc`) makes warnings fail the run, as today. It does not change severities in the output.
