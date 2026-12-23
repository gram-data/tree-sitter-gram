# Contract: library API (`gram-data`)

Unchanged: `lint::LintOptions { strict }`, `lint::lint_source`, `lint::lint_file`, `SymbolIndex`'s public methods.

Added (names provisional until step 1):

```rust
pub enum Scope { File, Workspace }

#[derive(Default)]
pub struct Config { pub scope: Scope, pub strict: bool /* ... */ }
impl Config {
    pub fn parse(text: &str) -> Result<Config, ConfigError>;
    pub fn discover(start: &Path) -> Result<Option<(PathBuf, Config)>, ConfigError>;
}

pub mod lint {
    /// Resolves names across `files` (paths relative to the config directory).
    pub fn lint_workspace(files: &[(String, String)], opts: &LintOptions) -> Vec<(String, Vec<Diagnostic>)>;
}
```

`lint_source` stays per-file and now also reports `unresolved-reference`.
