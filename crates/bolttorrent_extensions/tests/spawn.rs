//! Starts an extension's real process through the detected Python (skipped with a note when
//! there is none): the handshake, an event, and a call back into the host.

use std::{
    path::PathBuf,
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

use bolttorrent_extensions::{Backend, EventPayload, Manifest, RpcError, Session, TorrentInfo};
use parking_lot::Mutex;
use serde_json::{Value, json};

const PLUGIN: &str = r#"
import json, sys

def send(v):
    sys.stdout.write(json.dumps(v) + "\n")
    sys.stdout.flush()

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    if msg.get("method") == "initialize":
        send({"jsonrpc": "2.0", "id": msg["id"], "result": {"ok": True}})
    elif msg.get("method") == "event" and msg["params"]["type"] == "torrent.completed":
        send({"jsonrpc": "2.0", "id": 7, "method": "notify",
              "params": {"title": "Done", "body": msg["params"]["torrent"]["name"]}})
    elif msg.get("method") == "shutdown":
        break
"#;

struct Recorder {
    calls: Mutex<Vec<(String, Value)>>,
}

#[async_trait::async_trait]
impl Backend for Recorder {
    async fn call(&self, plugin: &str, _method: &str, params: Value) -> Result<Value, RpcError> {
        self.calls.lock().push((plugin.to_owned(), params.clone()));
        Ok(json!({"ok": true}))
    }
}

fn python() -> Option<PathBuf> {
    for name in ["python3", "python"] {
        let ok = Command::new(name)
            .args(["-c", "import sys; print(sys.version)"])
            .output()
            .is_ok_and(|o| o.status.success());
        if ok {
            return Some(PathBuf::from(name));
        }
    }
    eprintln!("No usable Python on this computer: the spawn run is skipped");
    None
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_real_extension_starts_takes_an_event_and_calls_back() {
    let Some(python) = python() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.py"), PLUGIN).unwrap();
    let manifest = Manifest::parse(&format!(
        r#"{{"id":"recorder","name":"Recorder","version":"1","api":1,
            "entry":[{},"main.py"],"events":["torrent.completed"],"permissions":["notify"]}}"#,
        serde_json::to_string(&python.display().to_string()).unwrap()
    ))
    .unwrap();
    let recorder = Arc::new(Recorder {
        calls: Mutex::default(),
    });
    let session = Session::start(manifest, dir.path(), recorder.clone(), json!({}))
        .await
        .expect("the python extension starts");
    session.event(&EventPayload {
        kind: "torrent.completed".into(),
        torrent: Some(TorrentInfo {
            hash: "abc".into(),
            name: "ubuntu.iso".into(),
            ..Default::default()
        }),
        at_unix: 1,
        text: String::new(),
        hash: Some("abc".into()),
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(call) = recorder.calls.lock().first().cloned() {
            assert_eq!(call.0, "recorder");
            assert_eq!(call.1["title"], "Done");
            assert_eq!(call.1["body"], "ubuntu.iso");
            break;
        }
        assert!(Instant::now() < deadline, "the extension never called back");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    drop(session);
}
