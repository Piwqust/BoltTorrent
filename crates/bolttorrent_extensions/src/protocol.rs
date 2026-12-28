//! The shapes that cross the pipe: what an extension may ask for, what the host sends it, and
//! the events both sides know by name.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The protocol version a manifest asks for. A host refuses what it doesn't know.
pub const API_VERSION: u32 = 1;

/// The events a manifest may subscribe to, as the host names them.
pub const EVENTS: [&str; 8] = [
    "app.started",
    "app.stopping",
    "torrent.added",
    "torrent.completed",
    "torrent.removed",
    "torrent.check.done",
    "torrent.ratio.reached",
    "torrent.error",
];

/// What an extension may do to the host, declared in its manifest and granted by the person
/// when it is switched on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Permission {
    #[serde(rename = "torrent.read")]
    TorrentRead,
    #[serde(rename = "torrent.modify")]
    TorrentModify,
    #[serde(rename = "notify")]
    Notify,
}

impl Permission {
    pub fn as_str(self) -> &'static str {
        match self {
            Permission::TorrentRead => "torrent.read",
            Permission::TorrentModify => "torrent.modify",
            Permission::Notify => "notify",
        }
    }
}

/// A torrent as an extension sees it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct TorrentInfo {
    pub hash: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub save_path: String,
    #[serde(default)]
    pub content_path: String,
    #[serde(default)]
    pub size: u64,
    /// 0.0 to 1.0.
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub ratio: f64,
    #[serde(default)]
    pub added_unix: u64,
}

/// `event` notification: the name of the event and, for a torrent's, the torrent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EventPayload {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torrent: Option<TorrentInfo>,
    #[serde(default)]
    pub at_unix: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The torrent's info hash, also for a removed one whose row is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// A JSON-RPC error object, in a response or on a error reply of the host.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

/// The host refused: the manifest did not ask for that permission.
pub const DENIED: i64 = -32001;
/// The method is not one of the host's.
pub const NO_METHOD: i64 = -32601;
/// The parameters of a method are missing or of the wrong shape.
pub const BAD_PARAMS: i64 = -32602;
/// The extension did not answer, or went away while it was asked.
pub const GONE: i64 = -32000;

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn method_not_found(method: &str) -> Self {
        Self::new(NO_METHOD, format!("no such method: {method}"))
    }

    pub fn denied(permission: Permission) -> Self {
        Self::new(
            DENIED,
            format!("the manifest does not ask for {}", permission.as_str()),
        )
    }

    pub fn bad_params(why: impl Into<String>) -> Self {
        Self::new(BAD_PARAMS, why)
    }

    pub fn gone(why: impl Into<String>) -> Self {
        Self::new(GONE, why)
    }
}

/// A line read from either side. A request has `id` and `method`; a notification has only
/// `method`; a response has `id` and `result` or `error`.
#[derive(Deserialize, Debug)]
pub struct Incoming {
    #[serde(default)]
    pub id: Option<Value>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub params: Option<Value>,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub error: Option<RpcError>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_serialize_as_dotted_names() {
        for p in [
            Permission::TorrentRead,
            Permission::TorrentModify,
            Permission::Notify,
        ] {
            let text = serde_json::to_string(&p).unwrap();
            assert_eq!(text, format!("\"{}\"", p.as_str()));
            let back: Permission = serde_json::from_str(&text).unwrap();
            assert_eq!(back, p);
        }
    }

    #[test]
    fn reads_requests_notifications_and_responses() {
        let req: Incoming =
            serde_json::from_str(r#"{"jsonrpc":"2.0","id":7,"method":"torrent.add","params":{}}"#)
                .unwrap();
        assert_eq!(req.method.as_deref(), Some("torrent.add"));
        assert_eq!(req.id, Some(Value::from(7)));

        let note: Incoming =
            serde_json::from_str(r#"{"jsonrpc":"2.0","method":"event","params":{}}"#).unwrap();
        assert!(note.id.is_none());
        assert_eq!(note.method.as_deref(), Some("event"));

        let resp: Incoming =
            serde_json::from_str(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#).unwrap();
        assert!(resp.method.is_none());
        assert_eq!(resp.result, Some(serde_json::json!({"ok": true})));
    }
}
