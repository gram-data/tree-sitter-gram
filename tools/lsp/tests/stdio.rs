//! End-to-end tests: run `gram-lsp stdio` and speak JSON-RPC to it.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const URI: &str = "file:///test.gram";

struct Client {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl Client {
    /// Spawn the server without performing the initialize handshake.
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_gram-lsp"))
            .arg("stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn gram-lsp");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            stdin,
            stdout,
            next_id: 0,
        }
    }

    /// Handshake with `root` as the workspace folder (indexes its `.gram` files).
    fn start_in(root: &std::path::Path) -> Self {
        let mut c = Self::spawn();
        let uri = format!("file://{}", root.display());
        c.request(
            "initialize",
            json!({"processId": null, "rootUri": uri, "capabilities": {}}),
        );
        c.notify("initialized", json!({}));
        c
    }

    fn open_at(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": uri, "languageId": "gram", "version": 1, "text": text}}),
        );
    }

    /// Wait for a publishDiagnostics for `uri`; return its diagnostics.
    fn diagnostics_for(&mut self, uri: &str) -> Vec<Value> {
        loop {
            let m = self.read();
            if m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == uri {
                return m["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    }

    fn start() -> Self {
        let mut c = Self::spawn();
        c.request(
            "initialize",
            json!({"processId": null, "rootUri": null, "capabilities": {}}),
        );
        c.notify("initialized", json!({}));
        c
    }

    fn send(&mut self, msg: Value) {
        let body = msg.to_string();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        self.stdin.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut len = 0usize;
        loop {
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).unwrap() > 0,
                "server closed stdout"
            );
            let line = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut buf = vec![0; len];
        self.stdout.read_exact(&mut buf).unwrap();
        serde_json::from_slice(&buf).unwrap()
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Send a request and return its result, skipping unrelated messages.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let m = self.read();
            if m.get("id") == Some(&json!(id)) && m.get("method").is_none() {
                return m["result"].clone();
            }
        }
    }

    /// Wait for the next publishDiagnostics and return its diagnostics.
    fn diagnostics(&mut self) -> Vec<Value> {
        loop {
            let m = self.read();
            if m["method"] == "textDocument/publishDiagnostics" {
                return m["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    }

    fn open(&mut self, text: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": URI, "languageId": "gram", "version": 1, "text": text}}),
        );
        self.diagnostics()
    }

    fn change(&mut self, version: i32, text: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": URI, "version": version},
                "contentChanges": [{"text": text}]
            }),
        );
        self.diagnostics()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const ERROR: i64 = 1;
const WARNING: i64 = 2;

fn codes(diags: &[Value]) -> Vec<&str> {
    diags.iter().map(|d| d["code"].as_str().unwrap()).collect()
}

#[test]
fn initialize_advertises_capabilities() {
    let mut c = Client::spawn();
    let result = c.request(
        "initialize",
        json!({"processId": null, "rootUri": null, "capabilities": {}}),
    );
    assert_eq!(result["serverInfo"]["name"], "gram-lsp");
    let caps = &result["capabilities"];
    assert_eq!(caps["hoverProvider"], true);
    assert_eq!(caps["definitionProvider"], true);
    assert_eq!(caps["referencesProvider"], true);
    assert!(caps["completionProvider"].is_object());
}

#[test]
fn shutdown_succeeds() {
    let mut c = Client::start();
    assert!(c.request("shutdown", Value::Null).is_null());
}

#[test]
fn clean_document_has_no_diagnostics() {
    let mut c = Client::start();
    assert!(c
        .open("(alice {name: \"Alice\", tags: []})-[:KNOWS]->(bob)\n")
        .is_empty());
}

#[test]
fn syntax_error_is_reported_as_error() {
    let mut c = Client::start();
    let d = c.open("(alice\n");
    assert!(!d.is_empty());
    assert!(d.iter().all(|x| x["severity"] == ERROR), "{d:?}");
}

#[test]
fn trailing_comma_is_reported_as_warning_at_the_comma() {
    let mut c = Client::start();
    let d = c.open("(n {a: 1, b: [1, 2,],})\n");
    assert_eq!(codes(&d), vec!["trailing-comma", "trailing-comma"]);
    assert!(d.iter().all(|x| x["severity"] == WARNING));
    // Positions are the commas themselves: the array's, then the record's.
    assert_eq!(d[0]["range"]["start"], json!({"line": 0, "character": 18}));
    assert_eq!(d[1]["range"]["start"], json!({"line": 0, "character": 20}));
    assert_eq!(d[0]["source"], "gram-lsp");
}

#[test]
fn editing_a_document_republishes_diagnostics() {
    let mut c = Client::start();
    assert_eq!(codes(&c.open("(n {a: 1,})\n")), vec!["trailing-comma"]);
    assert!(c.change(2, "(n {a: 1})\n").is_empty());
}

#[test]
fn goto_definition_finds_a_node_in_the_same_document() {
    let mut c = Client::start();
    // A bare `(a)` defines `a` when nothing qualified does: the first occurrence is the definition.
    let text = "(a)\n(b)-->(a)\n";
    assert!(c.open(text).is_empty());
    let r = c.request(
        "textDocument/definition",
        json!({
            "textDocument": {"uri": URI},
            "position": {"line": 1, "character": 7}
        }),
    );
    assert_eq!(r["uri"], URI, "{r:?}");
    assert_eq!(r["range"]["start"]["line"], 0, "{r:?}");
}

#[test]
fn goto_definition_prefers_the_qualified_occurrence() {
    let mut c = Client::start();
    let text = "(b)-->(a)\n(a:Person)\n";
    assert!(c.open(text).is_empty());
    let r = c.request(
        "textDocument/definition",
        json!({
            "textDocument": {"uri": URI},
            "position": {"line": 0, "character": 7}
        }),
    );
    assert_eq!(r["range"]["start"]["line"], 1, "{r:?}");
}

#[test]
fn unresolved_reference_is_reported_as_warning() {
    let mut c = Client::start();
    let d = c.open("[s | a, b]\n(a:Person)\n");
    assert_eq!(codes(&d), vec!["unresolved-reference"]);
    assert_eq!(d[0]["severity"], 2);
}

#[test]
fn duplicate_definition_is_reported_as_error() {
    let mut c = Client::start();
    let d = c.open("(a:Person)\n(a:Employee)\n");
    assert_eq!(codes(&d), vec!["duplicate-element"]);
    assert_eq!(d[0]["severity"], 1);
    assert_eq!(d[0]["range"]["start"]["line"], 1);
}

fn project(rc: Option<&str>) -> (tempfile::TempDir, String, String) {
    let d = tempfile::TempDir::new().unwrap();
    let root = d.path().to_path_buf();
    if let Some(rc) = rc {
        std::fs::write(root.join(".gramrc"), rc).unwrap();
    }
    std::fs::write(root.join("a.gram"), "(a:Person)\n").unwrap();
    std::fs::write(root.join("b.gram"), "[s | a]\n").unwrap();
    let uri = |n: &str| format!("file://{}", root.join(n).display());
    let (a, b) = (uri("a.gram"), uri("b.gram"));
    (d, a, b)
}

fn definition(c: &mut Client, uri: &str, line: u32, character: u32) -> Value {
    c.request(
        "textDocument/definition",
        json!({"textDocument": {"uri": uri}, "position": {"line": line, "character": character}}),
    )
}

#[test]
fn file_scope_does_not_resolve_across_files() {
    let (d, a, b) = project(None);
    let mut c = Client::start_in(d.path());
    c.open_at(&b, "[s | a]\n");
    let diags = c.diagnostics_for(&b);
    assert_eq!(codes(&diags), vec!["unresolved-reference"]);
    assert!(definition(&mut c, &b, 0, 5).is_null());
    let _ = a;
}

#[test]
fn workspace_scope_resolves_across_files() {
    let (d, a, b) = project(Some("{ scope: workspace }"));
    let mut c = Client::start_in(d.path());
    c.open_at(&b, "[s | a]\n");
    assert!(c.diagnostics_for(&b).is_empty());
    let r = definition(&mut c, &b, 0, 5);
    assert_eq!(r["uri"], a, "{r:?}");
}

#[test]
fn invalid_gramrc_is_reported_and_defaults_apply() {
    let (d, _a, b) = project(Some("{ nope: 1 }"));
    let mut c = Client::start_in(d.path());
    c.open_at(&b, "[s | a]\n");
    let mut saw_message = false;
    loop {
        let m = c.read();
        if m["method"] == "window/showMessage" {
            assert!(m["params"]["message"]
                .as_str()
                .unwrap()
                .contains("unknown key"));
            saw_message = true;
        }
        if m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == b {
            break;
        }
    }
    assert!(saw_message);
}

#[test]
fn closing_a_document_keeps_it_in_the_workspace() {
    let (d, a, b) = project(Some("{ scope: workspace }"));
    let mut c = Client::start_in(d.path());
    c.open_at(&a, "(a:Person)\n");
    c.open_at(&b, "[s | a]\n");
    c.notify("textDocument/didClose", json!({"textDocument": {"uri": a}}));
    let r = definition(&mut c, &b, 0, 5);
    assert_eq!(r["uri"], a, "{r:?}");
    // And b is still clean after the close republished diagnostics.
    c.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": b, "version": 2},
            "contentChanges": [{"text": "[s | a]\n"}]
        }),
    );
    assert!(c.diagnostics_for(&b).is_empty());
}
