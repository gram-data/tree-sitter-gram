# Quickstart: validation scenarios

Prerequisites: `export PATH=$PWD/node_modules/.bin:$PATH`; `cargo build --workspace`. `gram` is `target/debug/gram`.

## 1. Whole-file duplicates and normalized names
```bash
printf '(a:Person)\n[s | (a:Employee)]\n' | gram lint
printf '(1:X)\n(`1`:Y)\n' | gram lint
```
Expect `duplicate-element` errors on the second `a` and the second `1`, with line and column of the first.

## 2. Definitions and references
```bash
printf '(a)\n(b)-->(a)\n' | gram lint --json
```
Expect no diagnostics. `(a)` first occurrence is the definition.

## 3. Unresolved reference
```bash
printf '[s | a, b]\n(a:Person)\n' | gram lint
```
Expect one `unresolved-reference` warning on `b`; exit 0, or 1 with `--strict`.

## 4. `.gramrc`
```bash
mkdir -p /tmp/g && cd /tmp/g
echo '{ scope: "workspace" }' > .gramrc
printf '(a:Person)\n' > a.gram
printf '[s | a]\n' > b.gram
gram lint .        # composite: b.gram's reference resolves to a.gram
gram lint b.gram   # independent file: unresolved-reference warning
echo '{ nope: 1 }' > .gramrc && gram lint .   # fatal, exit 2
```

## 5. Workspace order
Two files each containing only `(a)`: the definition is in the file that sorts first by relative path; no duplicate error.

## 6. LSP
`cargo test -p gram-lsp`: goto-definition is file-local in file scope, and resolves across files only when a `.gramrc` sets `scope: "workspace"`.

## 7. Regression
`tree-sitter test` and `cargo test --workspace` pass. Spec success criteria SC-001..SC-006 map to the scenario tests named in `tasks.md`.
