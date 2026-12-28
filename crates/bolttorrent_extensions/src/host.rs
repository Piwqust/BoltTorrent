//! The host side of one running extension: newline-delimited JSON-RPC 2.0 over its stdin and
//! stdout. The session owns the child (`kill_on_drop`), so dropping it ends the program.
//!
//! The reader task handles both directions it can see: responses to the host's requests and
//! calls the extension makes back. Calls are answered on a task of their own, so a slow
//! backend never stops an event or a response from being read.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use anyhow::{Context as _, Result};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt as _, AsyncRead, AsyncWrite, AsyncWriteExt as _, BufReader},
    process::Child,
    sync::{mpsc, oneshot},
};

use crate::{
    api::{self, Backend},
    manifest::Manifest,
    process,
    protocol::{API_VERSION, EventPayload, Incoming, RpcError},
};

/// How long an extension may take to answer one request or say it is ready.
pub const ANSWER_LIMIT: Duration = Duration::from_secs(10);

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>>>;

pub struct Session {
    manifest: Arc<Manifest>,
    out: mpsc::UnboundedSender<String>,
    pending: Pending,
    next_id: AtomicU64,
    gone: Arc<AtomicBool>,
    child: Option<Child>,
}

impl Session {
    /// Starts the extension's program and attaches to it, without the handshake yet.
    pub fn spawn(
        manifest: Manifest,
        dir: &std::path::Path,
        backend: Arc<dyn Backend>,
    ) -> Result<Self> {
        let started = process::spawn(&manifest, dir)?;
        Ok(Self::attach(
            manifest,
            started.stdout,
            started.stdin,
            backend,
            Some(started.child),
        ))
    }

    /// Starts the program, attaches and completes `initialize`; an extension that does not
    /// answer in time is dropped, which kills it.
    pub async fn start(
        manifest: Manifest,
        dir: &std::path::Path,
        backend: Arc<dyn Backend>,
        config: Value,
    ) -> Result<Self> {
        let session = Self::spawn(manifest, dir, backend).context("starting the extension")?;
        let id = session.manifest.id.clone();
        session
            .initialize(config)
            .await
            .map_err(|e| anyhow::anyhow!("extension {id} did not start: {}", e.message))?;
        Ok(session)
    }

    /// Attaches to an already flowing pair of pipes. Tests hand it the two ends of
    /// `tokio::io::duplex`; `spawn` hands it a child's stdin and stdout.
    pub fn attach(
        manifest: Manifest,
        reader: impl AsyncRead + Unpin + Send + 'static,
        writer: impl AsyncWrite + Unpin + Send + 'static,
        backend: Arc<dyn Backend>,
        child: Option<Child>,
    ) -> Self {
        let manifest = Arc::new(manifest);
        let (out, mut lines_out) = mpsc::unbounded_channel::<String>();
        let pending: Pending = Arc::default();
        let gone = Arc::new(AtomicBool::new(false));

        let writer_gone = gone.clone();
        tokio::spawn(async move {
            let mut writer = writer;
            while let Some(line) = lines_out.recv().await {
                let sent = async {
                    writer.write_all(line.as_bytes()).await?;
                    writer.write_all(b"\n").await?;
                    writer.flush().await
                }
                .await;
                if sent.is_err() {
                    break;
                }
            }
            writer_gone.store(true, Ordering::SeqCst);
        });

        let answers = out.clone();
        let read_manifest = manifest.clone();
        let read_pending = pending.clone();
        let read_gone = gone.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<Incoming>(line) else {
                    tracing::warn!(
                        target: "bolttorrent::extensions",
                        "[{}] sent a line that is not JSON-RPC",
                        read_manifest.id
                    );
                    continue;
                };
                if let Some(method) = msg.method {
                    let id = msg.id;
                    let manifest = read_manifest.clone();
                    let backend = backend.clone();
                    let answers = answers.clone();
                    let params = msg.params.unwrap_or(Value::Null);
                    tokio::spawn(async move {
                        let result = api::call(&manifest, backend.as_ref(), &method, params).await;
                        if let Some(id) = id {
                            let reply = match result {
                                Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
                                Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
                            };
                            let _ = answers.send(reply.to_string());
                        } else if let Err(e) = result {
                            tracing::warn!(
                                target: "bolttorrent::extensions",
                                "[{}] {method} failed: {}",
                                manifest.id,
                                e.message
                            );
                        }
                    });
                } else if let Some(id) = msg.id {
                    let n = id.as_u64().unwrap_or(u64::MAX);
                    let waiting = read_pending.lock().remove(&n);
                    if let Some(tx) = waiting {
                        let r = match msg.error {
                            Some(e) => Err(e),
                            None => Ok(msg.result.unwrap_or(Value::Null)),
                        };
                        let _ = tx.send(r);
                    }
                }
            }
            read_gone.store(true, Ordering::SeqCst);
            let waiting: Vec<_> = read_pending.lock().drain().map(|(_, tx)| tx).collect();
            for tx in waiting {
                let _ = tx.send(Err(RpcError::gone("the extension exited")));
            }
        });

        Self {
            manifest,
            out,
            pending,
            next_id: AtomicU64::new(0),
            gone,
            child,
        }
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Whether the extension's pipes are still open.
    pub fn alive(&self) -> bool {
        !self.gone.load(Ordering::SeqCst)
    }

    /// Sends a request and waits for its answer, at most `limit`.
    pub async fn ask(
        &self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, RpcError> {
        if !self.alive() {
            return Err(RpcError::gone("the extension exited"));
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(id, tx);
        let line =
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        if self.out.send(line).is_err() {
            self.pending.lock().remove(&id);
            return Err(RpcError::gone("the extension exited"));
        }
        match tokio::time::timeout(limit, rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err(RpcError::gone("the extension exited")),
            Err(_) => {
                self.pending.lock().remove(&id);
                Err(RpcError::gone(format!(
                    "the extension did not answer {method} in time"
                )))
            }
        }
    }

    /// The handshake: says the protocol version and hands the extension its settings.
    pub async fn initialize(&self, config: Value) -> Result<Value, RpcError> {
        self.ask(
            "initialize",
            json!({"api": API_VERSION, "config": config}),
            ANSWER_LIMIT,
        )
        .await
    }

    /// Sends a notification; nothing waits for an answer.
    pub fn notify(&self, method: &str, params: Value) {
        if !self.alive() {
            return;
        }
        let line = json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string();
        let _ = self.out.send(line);
    }

    /// Sends an event the extension subscribed to; an event it didn't subscribe to is not sent.
    pub fn event(&self, payload: &EventPayload) {
        if !self.manifest.subscribes(&payload.kind) {
            return;
        }
        if let Ok(v) = serde_json::to_value(payload) {
            self.notify("event", v);
        }
    }

    /// Sends the action the person chose from a torrent's menu.
    pub fn command(&self, id: &str, hash: &str) {
        self.notify("command", json!({"id": id, "hash": hash}));
    }

    pub fn shutdown(&self) {
        self.notify("shutdown", json!({}));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shutdown();
        // Dropping `child` (kill_on_drop) ends the program.
        let _ = self.child.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::DENIED;
    use std::time::Instant;
    use tokio::{
        io::duplex,
        io::{BufReader, DuplexStream, ReadHalf, WriteHalf},
    };

    struct FakeBackend {
        calls: Mutex<Vec<(String, String)>>,
    }

    #[async_trait::async_trait]
    impl Backend for FakeBackend {
        async fn call(&self, plugin: &str, method: &str, params: Value) -> Result<Value, RpcError> {
            self.calls
                .lock()
                .push((plugin.to_owned(), method.to_owned()));
            match method {
                "torrent.list" => Ok(json!([{"hash": "abc", "name": "A"}])),
                "torrent.get" => Ok(json!({"hash": params["hash"], "name": "A"})),
                _ => Ok(json!(null)),
            }
        }
    }

    fn backend() -> Arc<FakeBackend> {
        Arc::new(FakeBackend {
            calls: Mutex::default(),
        })
    }

    fn manifest(events: &str, permissions: &str) -> Manifest {
        Manifest::parse(&format!(
            r#"{{"id":"fake","name":"Fake","version":"1","api":1,"entry":["fake"],
                "events":[{events}],"commands":[{{"id":"go","title":"Go"}}],
                "permissions":[{permissions}]}}"#
        ))
        .unwrap()
    }

    /// The extension's end of the pipe: reads the host's lines and writes its own.
    struct Wire {
        lines: tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
        out: WriteHalf<DuplexStream>,
    }

    impl Wire {
        fn new(stream: DuplexStream) -> Self {
            let (read, out) = tokio::io::split(stream);
            Self {
                lines: BufReader::new(read).lines(),
                out,
            }
        }

        async fn send(&mut self, v: Value) {
            let line = v.to_string();
            self.out.write_all(line.as_bytes()).await.unwrap();
            self.out.write_all(b"\n").await.unwrap();
            self.out.flush().await.unwrap();
        }

        async fn next(&mut self) -> Value {
            let line = self
                .lines
                .next_line()
                .await
                .expect("the pipe stayed open")
                .expect("a line");
            serde_json::from_str(&line).unwrap()
        }
    }

    #[tokio::test]
    async fn initializes_delivers_events_and_checks_permissions() {
        let (host_io, plugin_io) = duplex(64 * 1024);
        let (host_read, host_write) = tokio::io::split(host_io);
        let backend = backend();
        let seen = Arc::new(Mutex::new(Vec::<Value>::new()));
        let by_plugin = seen.clone();
        let plugin = tokio::spawn(async move {
            let mut w = Wire::new(plugin_io);
            // The handshake comes first, with the protocol version.
            let init = w.next().await;
            assert_eq!(init["method"], "initialize");
            assert_eq!(init["params"]["api"], API_VERSION);
            w.send(json!({"jsonrpc": "2.0", "id": init["id"], "result": {"ok": true}}))
                .await;

            // Then the event it subscribed to.
            let ev = w.next().await;
            assert_eq!(ev["method"], "event");
            assert_eq!(ev["params"]["type"], "torrent.completed");
            assert_eq!(ev["params"]["torrent"]["hash"], "abc");
            by_plugin.lock().push(ev);

            // A call its manifest allows, and one it doesn't.
            w.send(json!({"jsonrpc": "2.0", "id": 100, "method": "torrent.list", "params": {}}))
                .await;
            w.send(json!({"jsonrpc": "2.0", "id": 101, "method": "torrent.remove", "params": {"hash": "abc"}}))
                .await;
            // Replies are handled on their own tasks, so the command may slip between them.
            let (mut replies, mut commanded) = (0, false);
            while replies < 2 || !commanded {
                let m = w.next().await;
                if m.get("id").is_some() {
                    if m["id"].as_u64() == Some(100) {
                        assert_eq!(m["result"][0]["hash"], "abc");
                    } else {
                        assert_eq!(m["id"].as_u64(), Some(101));
                        assert_eq!(m["error"]["code"], DENIED);
                    }
                    replies += 1;
                } else {
                    assert_eq!(
                        m["method"], "command",
                        "only the subscribed event is sent: {m}"
                    );
                    assert_eq!(m["params"]["id"], "go");
                    assert_eq!(m["params"]["hash"], "abc");
                    commanded = true;
                }
                by_plugin.lock().push(m);
            }
        });

        let session = Session::attach(
            manifest(r#""torrent.completed""#, r#""torrent.read""#),
            host_read,
            host_write,
            backend.clone(),
            None,
        );
        session.initialize(json!({"k": 1})).await.unwrap();
        session.event(&EventPayload {
            kind: "torrent.completed".into(),
            torrent: Some(crate::protocol::TorrentInfo {
                hash: "abc".into(),
                name: "A".into(),
                ..Default::default()
            }),
            at_unix: 1,
            text: String::new(),
            hash: Some("abc".into()),
        });
        // An event it did not ask for is not sent at all: after the event above, the next line
        // the extension reads is the command.
        session.event(&EventPayload {
            kind: "torrent.added".into(),
            torrent: None,
            at_unix: 2,
            text: String::new(),
            hash: None,
        });
        session.command("go", "abc");

        tokio::time::timeout(Duration::from_secs(5), plugin)
            .await
            .expect("the fake extension kept up")
            .unwrap();
        assert_eq!(
            backend.calls.lock().clone(),
            vec![("fake".to_owned(), "torrent.list".to_owned())],
            "the refused call never reached the backend"
        );
        assert_eq!(seen.lock().len(), 4);
    }

    #[tokio::test]
    async fn a_silent_extension_times_out() {
        let (host_io, plugin_io) = duplex(1024);
        let (host_read, host_write) = tokio::io::split(host_io);
        let session = Session::attach(manifest("", ""), host_read, host_write, backend(), None);
        let began = Instant::now();
        let e = session
            .ask("initialize", json!({}), Duration::from_millis(80))
            .await
            .unwrap_err();
        assert!(e.message.contains("in time"), "{}", e.message);
        assert!(began.elapsed() < Duration::from_secs(2));
        let _keep_open = plugin_io;
    }

    #[tokio::test]
    async fn an_extension_that_exits_fails_what_waits() {
        let (host_io, plugin_io) = duplex(1024);
        let (host_read, host_write) = tokio::io::split(host_io);
        let session = Session::attach(manifest("", ""), host_read, host_write, backend(), None);
        drop(plugin_io);
        let mut gone = false;
        for _ in 0..100 {
            if !session.alive() {
                gone = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(gone, "the session noticed the closed pipe");
        let e = session
            .ask("initialize", json!({}), Duration::from_secs(2))
            .await
            .unwrap_err();
        assert!(e.message.contains("exited"), "{}", e.message);
    }
}
