//! A tiny HTTP server on 127.0.0.1 for tests of feeds and indexers: nothing leaves the computer.

use std::{sync::Arc, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

pub enum Reply {
    Ok(String),
    Status(u16),
    Slow(Duration),
}

impl Reply {
    pub fn ok(body: &str) -> Self {
        Self::Ok(body.to_owned())
    }
    pub fn status(code: u16) -> Self {
        Self::Status(code)
    }
    pub fn slow(d: Duration) -> Self {
        Self::Slow(d)
    }
}

/// Serves until the test ends; `handler` gets the path with its query. Returns the base address.
pub async fn serve(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handler = Arc::new(handler);
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let handler = handler.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut buf = [0u8; 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let text = String::from_utf8_lossy(&head);
                let path = text.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (code, body) = match handler(&path) {
                    Reply::Ok(b) => (200, b),
                    Reply::Status(c) => (c, String::new()),
                    Reply::Slow(d) => {
                        tokio::time::sleep(d).await;
                        (200, String::new())
                    }
                };
                let resp = format!(
                    "HTTP/1.1 {code} X\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    base
}
