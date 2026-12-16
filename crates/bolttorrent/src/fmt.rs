//! English number and time formatting for the UI.

pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn speed(bps: u64) -> String {
    format!("{}/s", bytes(bps))
}

pub fn ago(secs: u64) -> String {
    match secs {
        0..=4 => "just now".to_owned(),
        5..=59 => format!("{secs} s ago"),
        60..=3599 => format!("{} min ago", secs / 60),
        _ => format!("{} h ago", secs / 3600),
    }
}

pub fn percent(fraction: f32) -> String {
    format!("{:.0}%", (fraction * 100.0).clamp(0.0, 100.0))
}

/// English plural form for a whole number: 1 peer, 2 peers.
pub fn plural<'a>(n: u64, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 { one } else { many }
}

/// How many full copies of the release went out: "2.3 copies". A seeder cares about this more
/// than about a ratio: once one full copy is out, the swarm can live without them.
pub fn copies(uploaded: u64, total: u64) -> Option<String> {
    if total == 0 || uploaded == 0 {
        return None;
    }
    let r = uploaded as f64 / total as f64;
    let n = if r < 1.0 {
        format!("{r:.2}")
    } else {
        format!("{r:.1}")
    };
    let n = n.trim_end_matches('0').trim_end_matches('.');
    let unit = if n == "1" { "copy" } else { "copies" };
    Some(format!("{n} {unit}"))
}

/// A duration in words: "less than a minute", "4 min", "2 h 05 min".
pub fn span(secs: u64) -> String {
    match secs {
        0..=59 => "less than a minute".to_owned(),
        60..=3599 => format!("{} min", secs / 60),
        _ => format!("{} h {:02} min", secs / 3600, secs / 60 % 60),
    }
}

/// When something happens next: "in 29 min", "soon".
pub fn until(secs: u64) -> String {
    match secs {
        0..=59 => "soon".to_owned(),
        _ => format!("in {}", span(secs)),
    }
}

/// "2.2 MB/s" → ("2.2", "MB/s"): the number is drawn large, the unit small.
pub fn split_unit(text: &str) -> (String, String) {
    match text.rsplit_once(' ') {
        Some((n, u)) => (n.to_owned(), u.to_owned()),
        None => (text.to_owned(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(18_700_000_000), "17.4 GB");
        assert_eq!(speed(2 * 1024 * 1024), "2.0 MB/s");
    }

    #[test]
    fn times() {
        assert_eq!(ago(2), "just now");
        assert_eq!(ago(40), "40 s ago");
        assert_eq!(ago(300), "5 min ago");
        assert_eq!(ago(7300), "2 h ago");
        assert_eq!(span(30), "less than a minute");
        assert_eq!(span(125), "2 min");
        assert_eq!(span(7500), "2 h 05 min");
        assert_eq!(until(20), "soon");
        assert_eq!(until(1760), "in 29 min");
    }

    #[test]
    fn words() {
        assert_eq!(plural(0, "peer", "peers"), "peers");
        assert_eq!(plural(1, "peer", "peers"), "peer");
        assert_eq!(plural(2, "peer", "peers"), "peers");
        assert_eq!(plural(3, "peer", "peers"), "peers");
        assert_eq!(plural(5, "peer", "peers"), "peers");
        assert_eq!(plural(11, "peer", "peers"), "peers");
        assert_eq!(plural(21, "peer", "peers"), "peers");
        assert_eq!(plural(112, "peer", "peers"), "peers");
        assert_eq!(percent(0.43), "43%");
        assert_eq!(
            split_unit("2.2 MB/s"),
            ("2.2".to_owned(), "MB/s".to_owned())
        );
    }

    #[test]
    fn copies_of_a_release() {
        let gib = 1u64 << 30;
        assert_eq!(copies(0, gib), None);
        assert_eq!(copies(gib, 0), None);
        assert_eq!(
            copies(40 * gib, 17 * gib + gib / 2),
            Some("2.3 copies".to_owned())
        );
        assert_eq!(copies(gib * 35 / 100, gib), Some("0.35 copies".to_owned()));
        assert_eq!(copies(gib, gib), Some("1 copy".to_owned()));
        assert_eq!(copies(3 * gib, gib), Some("3 copies".to_owned()));
    }
}
