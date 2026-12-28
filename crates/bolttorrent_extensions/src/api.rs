//! The table of what an extension may call, and the boundary that checks it before the
//! backend hears of it. A method not in the table is refused, and so is a method whose
//! permission the manifest did not ask for.

use async_trait::async_trait;
use serde_json::Value;

use crate::{
    manifest::Manifest,
    protocol::{Permission, RpcError},
};

/// What the host does for an extension. `bolttorrent-services` implements this against the
/// engine and the settings; tests implement it to watch what gets through.
#[async_trait]
pub trait Backend: Send + Sync {
    /// Runs one checked method. `plugin` is the extension's id, for its own storage and log.
    async fn call(&self, plugin: &str, method: &str, params: Value) -> Result<Value, RpcError>;
}

/// The permission a method needs; `Ok(None)` for the methods any extension may call. Methods
/// the host has not are an error here, before the backend is asked.
pub fn check(manifest: &Manifest, method: &str) -> Result<(), RpcError> {
    let needed = match method {
        "torrent.list" | "torrent.get" => Some(Permission::TorrentRead),
        "torrent.add"
        | "torrent.remove"
        | "torrent.pause"
        | "torrent.resume"
        | "torrent.set_category"
        | "torrent.add_tags" => Some(Permission::TorrentModify),
        "notify" => Some(Permission::Notify),
        "log" | "storage.get" | "storage.set" => None,
        _ => return Err(RpcError::method_not_found(method)),
    };
    match needed {
        Some(p) if !manifest.may(p) => Err(RpcError::denied(p)),
        _ => Ok(()),
    }
}

/// Checks the permission, then calls the backend.
pub async fn call(
    manifest: &Manifest,
    backend: &dyn Backend,
    method: &str,
    params: Value,
) -> Result<Value, RpcError> {
    check(manifest, method)?;
    backend.call(&manifest.id, method, params).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::DENIED;

    fn manifest(permissions: &str) -> Manifest {
        Manifest::parse(&format!(
            r#"{{"id":"a","name":"A","version":"1","api":1,"entry":["a"],"permissions":[{permissions}]}}"#
        ))
        .unwrap()
    }

    #[test]
    fn asks_only_for_what_was_declared() {
        let read_only = manifest(r#""torrent.read""#);
        assert!(check(&read_only, "torrent.list").is_ok());
        assert!(check(&read_only, "torrent.get").is_ok());
        assert!(check(&read_only, "notify").is_err());
        assert!(check(&read_only, "torrent.remove").is_err());
        // Anything goes without a permission.
        assert!(check(&read_only, "log").is_ok());
        assert!(check(&read_only, "storage.get").is_ok());
        // Unknown methods never reach the backend.
        assert!(check(&read_only, "process.exec").is_err());
    }

    #[test]
    fn refusal_names_the_permission() {
        let none = manifest("");
        let e = check(&none, "torrent.add").unwrap_err();
        assert_eq!(e.code, DENIED);
        assert!(e.message.contains("torrent.modify"), "{}", e.message);
    }
}
