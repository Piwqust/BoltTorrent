//! The demo's made-up extensions: one switched on, one switched off.

use super::*;

pub(super) fn demo_rows() -> Vec<ExtensionRow> {
    let one = ExtensionManifest::parse(
        r#"{"id":"auto-sort","name":"Auto Sort","version":"0.1.0","api":1,
            "entry":["python","main.py"],"events":["torrent.completed"],
            "permissions":["torrent.modify","notify"]}"#,
    )
    .expect("the demo manifest");
    let two = ExtensionManifest::parse(
        r#"{"id":"webhook","name":"Webhook","version":"1.0.0","api":1,
            "entry":["webhook"],"events":["torrent.added","torrent.completed","torrent.removed"],
            "permissions":["torrent.read","notify"]}"#,
    )
    .expect("the demo manifest");
    vec![
        ExtensionRow {
            manifest: one,
            enabled: true,
            error: None,
        },
        ExtensionRow {
            manifest: two,
            enabled: false,
            error: None,
        },
    ]
}
