//! The authorities whose certificates are believed, on a Linux that has none: the smallest containers and many routers.
//! There not one address with https could be asked, and what makes the requests would not even start.

use std::{fmt::Write as _, fs, path::Path};

use base64::{Engine as _, prelude::BASE64_STANDARD};

/// Where the system's own are looked for first; also what a person names who wants others.
const NAMED: &str = "SSL_CERT_FILE";

/// Mozilla's list, which the program carries, goes into the data folder and is named to everything that reads certificates, the
/// programs started from here among them. Nothing happens where the system has a list. True: it had none.
///
/// Called while the program has one thread: it changes the environment.
pub fn bring_if_missing(data_dir: &Path) -> anyhow::Result<bool> {
    if !rustls_native_certs::load_native_certs().certs.is_empty() {
        return Ok(false);
    }
    let file = data_dir.join("certificates.pem");
    let ours = pem();
    // Not written on every start: such a computer often lives on a memory card.
    if fs::read(&file).ok().as_deref() != Some(ours.as_bytes()) {
        fs::write(&file, &ours)?;
    }
    // SAFETY: no other thread is there to read the environment.
    unsafe { std::env::set_var(NAMED, &file) };
    Ok(true)
}

fn pem() -> String {
    let mut out = String::from("# Mozilla's list of certificate authorities, as BoltTorrent carries it. Written again when it changes.\n");
    for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
        out.push_str("-----BEGIN CERTIFICATE-----\n");
        let text = BASE64_STANDARD.encode(cert);
        for line in text.as_bytes().chunks(64) {
            let _ = writeln!(out, "{}", String::from_utf8_lossy(line));
        }
        out.push_str("-----END CERTIFICATE-----\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_it_carries_is_read_as_the_systems_own() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("certificates.pem");
        fs::write(&file, pem()).unwrap();
        let read = rustls_native_certs::load_certs_from_paths(Some(&file), None);
        assert!(read.errors.is_empty(), "{:?}", read.errors);
        assert_eq!(read.certs.len(), webpki_root_certs::TLS_SERVER_ROOT_CERTS.len());
        assert!(read.certs.len() > 50 && read.certs.iter().all(|c| webpki_root_certs::TLS_SERVER_ROOT_CERTS.contains(c)));
    }
}
