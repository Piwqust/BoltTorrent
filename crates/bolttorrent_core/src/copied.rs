//! A request copied in a browser's developer tools with "Copy as cURL" (issue #226): how a link that needs a
//! sign-in is handed over. The command is read as text and never run. Of it only the address, the cookies, the
//! referrer and the browser's name are taken, and the password of a plain HTTP sign-in (`Authorization: Basic`).
//!
//! Every other header is left out. `Host` and `Range` are ours to say, `Accept-Encoding` would change the bytes of
//! the file. Of `Authorization` only `Basic` is what somebody typed into the browser's own sign-in for this very
//! server, as seedboxes have it; any other is a key a page's script gave to its own requests, often for much more
//! than one file.
//!
//! What is somebody's sign-in stays in memory ([`SignIn`]): it has no way into a file, and a text made of it says
//! nothing. It goes to the server it was copied for and to no other, whatever a redirect says.
//!
//! A name and a password in an address (`https://name:password@host/`) are such a sign-in too, in a copied request
//! and in an ordinary link: they are taken out of it, and the address is kept without them.

use std::{fmt, sync::Arc};

use base64::Engine as _;
use reqwest::header::{self, HeaderMap, HeaderValue};

use crate::direct::unescape_bytes;

/// Longer than any request a browser makes.
const LONGEST: usize = 256 << 10;

/// What goes with the requests for a link. Empty for an ordinary one.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct SignIn(Option<Arc<Parts>>);

#[derive(PartialEq, Eq, Hash)]
struct Parts {
    /// The scheme, the host and the port it was copied for.
    origin: url::Origin,
    cookies: Option<HeaderValue>,
    password: Option<HeaderValue>,
    referrer: Option<HeaderValue>,
    browser: Option<HeaderValue>,
}

/// Never what is in it.
impl fmt::Debug for SignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_empty() { "SignIn(none)" } else { "SignIn(…)" })
    }
}

impl SignIn {
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// It holds cookies or a password, not only what a browser tells everybody.
    pub fn is_secret(&self) -> bool {
        self.0.as_ref().is_some_and(|p| p.cookies.is_some() || p.password.is_some())
    }

    /// Adds to `headers` what the server of `url` may have: all of it where it was copied for, by the same scheme
    /// and port; the browser's name alone anywhere else.
    pub(crate) fn join(&self, url: &url::Url, headers: &mut HeaderMap) {
        let Some(p) = &self.0 else { return };
        let mut add = |name: header::HeaderName, value: &Option<HeaderValue>| {
            if let Some(v) = value {
                headers.insert(name, v.clone());
            }
        };
        add(header::USER_AGENT, &p.browser);
        if url.origin() == p.origin {
            add(header::COOKIE, &p.cookies);
            add(header::AUTHORIZATION, &p.password);
            add(header::REFERER, &p.referrer);
        }
    }
}

/// An http(s) link and what goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SignedLink {
    pub url: String,
    pub sign_in: SignIn,
}

impl SignedLink {
    pub fn host(&self) -> String {
        crate::direct::host(&self.url)
    }
}

/// An ordinary link; a name and a password in its address become its sign-in.
impl From<&str> for SignedLink {
    fn from(url: &str) -> Self {
        let Some((url, password)) = apart(url) else {
            return Self { url: url.to_owned(), sign_in: SignIn::default() };
        };
        let parts = Parts { origin: url.origin(), cookies: None, password: Some(password), referrer: None, browser: None };
        Self { url: url.into(), sign_in: SignIn(Some(Arc::new(parts))) }
    }
}

impl From<&String> for SignedLink {
    fn from(url: &String) -> Self {
        url.as_str().into()
    }
}

/// The address without the name and the password in it, and what they are in a header; None: it has none.
fn apart(link: &str) -> Option<(url::Url, HeaderValue)> {
    let mut url = url::Url::parse(link).ok().filter(|u| link.contains('@') && matches!(u.scheme(), "http" | "https"))?;
    if url.username().is_empty() && url.password().is_none() {
        return None;
    }
    let mut pair = unescape_bytes(url.username());
    pair.push(b':');
    pair.extend(unescape_bytes(url.password().unwrap_or_default()));
    let mut password = HeaderValue::from_str(&format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(pair))).ok()?;
    password.set_sensitive(true);
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    Some((url, password))
}

/// Why a copied request cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiedTrouble {
    /// PowerShell, `fetch(…)`, wget.
    OtherKind,
    Several,
    NoAddress,
    /// A form or the like, which gives no file.
    SendsData,
    Broken,
}

impl fmt::Display for CopiedTrouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OtherKind => "This is another form of a copied request. Choose \"Copy as cURL\" in the browser, for bash or for cmd",
            Self::Several => "There are several requests here. Copy only the one that gives the file",
            Self::NoAddress => "There is no http:// or https:// address in this command",
            Self::SendsData => "This request sends something to the site. Copy the one that gives the file",
            Self::Broken => "This command is not whole. Copy it in the browser once more",
        })
    }
}

impl std::error::Error for CopiedTrouble {}

/// The link in a copied request; None: `text` is no such thing.
pub fn copied_request(text: &str) -> Option<Result<SignedLink, CopiedTrouble>> {
    let text = text.trim();
    let word = text.split_whitespace().next()?.to_ascii_lowercase();
    if is_curl(&word) {
        return Some(read(text));
    }
    let others = ["invoke-webrequest", "invoke-restmethod", "iwr", "wget", "$session", "$session="];
    let calls = ["fetch(", "await fetch("];
    let start: String = text.chars().take(16).flat_map(char::to_lowercase).collect();
    // "wget" alone, or a word like it at the start of some text, is not taken for a command.
    let is_other = others.contains(&word.as_str()) && text.contains("://") || calls.iter().any(|c| start.starts_with(c));
    is_other.then_some(Err(CopiedTrouble::OtherKind))
}

fn is_curl(word: &str) -> bool {
    word.eq_ignore_ascii_case("curl") || word.eq_ignore_ascii_case("curl.exe")
}

/// Options with a value of their own that says nothing to us: it must not be taken for the address.
const WITH_VALUE: [&str; 21] = [
    "-o", "--output", "-x", "--proxy", "-m", "--max-time", "--connect-timeout", "-w", "--write-out", "-c", "--cookie-jar", "-r",
    "--range", "-K", "--config", "-E", "--cert", "--key", "--cacert", "--resolve", "--retry",
];
const SENDS: [&str; 12] = [
    "-d", "--data", "--data-raw", "--data-binary", "--data-ascii", "--data-urlencode", "--json", "-F", "--form", "--form-string",
    "-T", "--upload-file",
];

fn read(text: &str) -> Result<SignedLink, CopiedTrouble> {
    use CopiedTrouble::*;
    if text.len() > LONGEST {
        return Err(Broken);
    }
    // Written for cmd everything stands in `^"…^"`, by older browsers in `"…"`; for bash in `'…'` or `$'…'`.
    let for_cmd = text.contains("^\"") || text.find('"').is_some_and(|d| text.find('\'').is_none_or(|s| d < s));
    let words = if for_cmd { arguments(&without_carets(text)) } else { bash_words(text) }.ok_or(Broken)?;
    let mut words = words.into_iter().skip(1);
    let mut url: Option<String> = None;
    let mut cookies: Vec<String> = Vec::new();
    let (mut password, mut referrer, mut browser) = (None, None, None);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(Broken);
        let mut address = None;
        match word.as_str() {
            "-H" | "--header" => {
                let line = value()?;
                // "Name;" is a header without a value.
                let Some((name, said)) = line.split_once(':') else { continue };
                let said = said.trim().to_owned();
                match name.trim().to_ascii_lowercase().as_str() {
                    _ if said.is_empty() => {}
                    "cookie" => cookies.push(said),
                    "referer" => referrer = Some(said),
                    "user-agent" => browser = Some(said),
                    "authorization" if said.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("basic ")) => password = Some(said),
                    _ => {}
                }
            }
            "-b" | "--cookie" => {
                let said = value()?;
                // Without "=" it is the name of a file, and no file is read.
                if said.contains('=') {
                    cookies.push(said);
                }
            }
            "-A" | "--user-agent" => browser = Some(value()?),
            "-e" | "--referer" => referrer = Some(value()?),
            "-X" | "--request" => {
                if !value()?.eq_ignore_ascii_case("get") {
                    return Err(SendsData);
                }
            }
            "--url" => address = Some(value()?),
            w if SENDS.contains(&w) => return Err(SendsData),
            w if WITH_VALUE.contains(&w) => drop(value()?),
            w if is_curl(w) => return Err(Several),
            w if w.starts_with('-') => {}
            _ => address = Some(word),
        }
        let Some(address) = address.filter(|a| is_web(a)) else { continue };
        if url.as_ref().is_some_and(|u| *u != address) {
            return Err(Several);
        }
        url = Some(address);
    }
    let mut url = url.ok_or(NoAddress)?;
    let parsed = url::Url::parse(&url).ok().filter(|u| u.has_host()).ok_or(NoAddress)?;
    // A header is one line: nothing in it may begin another.
    let header = |text: &str| {
        let mut v = HeaderValue::from_bytes(text.as_bytes()).map_err(|_| Broken)?;
        v.set_sensitive(true);
        Ok(v)
    };
    let cookies = (!cookies.is_empty()).then(|| header(&cookies.join("; "))).transpose()?;
    let mut password = password.map(|p| header(&p)).transpose()?;
    if let Some((bare, typed)) = apart(&url) {
        url = bare.into();
        password.get_or_insert(typed);
    }
    // As a browser does: a page over https is not named to a server without it.
    let named = referrer.filter(|r| is_web(r) && (parsed.scheme() == "https" || !starts(r, "https://")));
    let referrer = named.and_then(|r| header(&r).ok());
    let browser = browser.and_then(|b| HeaderValue::from_str(&b).ok());
    let is_empty = [&cookies, &password, &referrer, &browser].iter().all(|v| v.is_none());
    let parts = Parts { origin: parsed.origin(), cookies, password, referrer, browser };
    Ok(SignedLink { url, sign_in: SignIn((!is_empty).then(|| Arc::new(parts))) })
}

fn starts(text: &str, with: &str) -> bool {
    text.get(..with.len()).is_some_and(|s| s.eq_ignore_ascii_case(with))
}

fn is_web(text: &str) -> bool {
    (starts(text, "http://") || starts(text, "https://")) && !text.contains(char::is_whitespace)
}

/// What cmd does with a line: outside quotes `^` gives the next character its plain meaning and goes, and at the
/// end of a line it joins the next one.
fn without_carets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut all = text.chars().filter(|&c| c != '\r').peekable();
    let mut quoted = false;
    while let Some(c) = all.next() {
        match c {
            '^' if !quoted => match all.next() {
                // A new line inside a value is written as `^` and two of them.
                Some('\n') => {
                    if all.next_if_eq(&'\n').is_some() {
                        out.push('\n');
                    }
                }
                Some(c) => out.push(c),
                None => {}
            },
            '"' => {
                quoted = !quoted;
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

/// The arguments a Windows program makes of its command line. None: a quote is not closed.
fn arguments(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let (mut quoted, mut slashes) = (false, 0);
    let mut all = line.chars().peekable();
    while let Some(c) = all.next() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        let before = std::mem::take(&mut slashes);
        if before > 0 {
            // Only before a quote does a backslash mean something.
            let kept = if c == '"' { before / 2 } else { before };
            word.get_or_insert_default().extend(std::iter::repeat_n('\\', kept));
        }
        match c {
            '"' if before % 2 == 1 => word.get_or_insert_default().push('"'),
            '"' if quoted && all.next_if_eq(&'"').is_some() => word.get_or_insert_default().push('"'),
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            c if c.is_whitespace() && !quoted => out.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    (!quoted).then_some(out)
}

/// The words of a bash line: `'…'`, `$'…'`, `"…"` and `\`. Nothing is put in for variables or commands. None: a
/// quote is not closed.
fn bash_words(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let mut all = line.chars().peekable();
    while let Some(c) = all.next() {
        match c {
            '\'' => {
                let w = word.get_or_insert_default();
                loop {
                    match all.next()? {
                        '\'' => break,
                        c => w.push(c),
                    }
                }
            }
            '$' if all.next_if_eq(&'\'').is_some() => word.get_or_insert_default().push_str(&escaped(&mut all)?),
            '"' => {
                let w = word.get_or_insert_default();
                loop {
                    match all.next()? {
                        '"' => break,
                        '\\' => match all.next()? {
                            '\n' => {}
                            c if "\"\\$`".contains(c) => w.push(c),
                            c => w.extend(['\\', c]),
                        },
                        c => w.push(c),
                    }
                }
            }
            // The end of a line, also when a box of one line has made a space of it.
            '\\' => match all.next() {
                Some(c) if !c.is_whitespace() => word.get_or_insert_default().push(c),
                _ => out.extend(word.take()),
            },
            c if c.is_whitespace() => out.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    Some(out)
}

/// The rest of `$'…'`, to its end.
fn escaped(all: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    // Browsers write what is no plain letter as UTF-16 (`\u0021`), two of them for one behind its first plane.
    fn digits(all: &mut std::iter::Peekable<std::str::Chars<'_>>, radix: u32, most: usize) -> Option<u32> {
        let mut n = None;
        for _ in 0..most {
            let Some(d) = all.peek().and_then(|c| c.to_digit(radix)) else { break };
            all.next();
            n = Some(n.unwrap_or(0) * radix + d);
        }
        n
    }
    let mut out: Vec<u16> = Vec::new();
    let put = |out: &mut Vec<u16>, c: char| out.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    loop {
        let c = match all.next()? {
            '\'' => return String::from_utf16(&out).ok(),
            '\\' => all.next()?,
            c => {
                put(&mut out, c);
                continue;
            }
        };
        match c {
            'n' => out.push(u16::from(b'\n')),
            'r' => out.push(u16::from(b'\r')),
            't' => out.push(u16::from(b'\t')),
            'u' => out.push(digits(all, 16, 4)? as u16),
            'x' => put(&mut out, char::from_u32(digits(all, 16, 2)?)?),
            c => put(&mut out, c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> SignedLink {
        copied_request(text).expect("a command").unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    fn trouble(text: &str) -> CopiedTrouble {
        copied_request(text).expect("a command").unwrap_err()
    }

    /// What goes to `url`, without the browser's name.
    fn sent(l: &SignedLink, url: &str) -> Vec<(String, String)> {
        let mut h = HeaderMap::new();
        l.sign_in.join(&url::Url::parse(url).unwrap(), &mut h);
        h.remove(header::USER_AGENT);
        let text = |v: &HeaderValue| String::from_utf8_lossy(v.as_bytes()).into_owned();
        let mut all: Vec<_> = h.iter().map(|(k, v)| (k.to_string(), text(v))).collect();
        all.sort();
        all
    }

    fn own(l: &SignedLink) -> Vec<(String, String)> {
        sent(l, &l.url)
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    /// The same request as Chrome and Edge write it for bash and for cmd, as Firefox does, and as older ones did.
    #[test]
    fn each_browsers_way_is_read() {
        let url = "https://files.example/get?a=1&b=%20x";
        let want = pairs(&[("cookie", "sid=a%2Fb!; t=\"q\""), ("referer", "https://files.example/list")]);
        let chrome = r#"curl 'https://files.example/get?a=1&b=%20x' \
  -H 'accept: text/html,*/*;q=0.8' \
  -H 'accept-encoding: gzip, br' \
  -b $'sid=a%2Fb\u0021; t="q"' \
  -H 'host: other.example' \
  -H 'range: bytes=5-' \
  -H 'referer: https://files.example/list' \
  -H 'sec-ch-ua: "Chromium";v="143"' \
  -H 'user-agent: Mozilla/5.0 (X11)'"#;
        let firefox = r#"curl 'https://files.example/get?a=1&b=%20x' --compressed -H 'User-Agent: Mozilla/5.0 (X11)' -H 'Accept-Encoding: gzip' -H 'Referer: https://files.example/list' -H $'Cookie: sid=a%2Fb\x21; t="q"'"#;
        let cmd = "curl ^\"https://files.example/get?a=1^&b=^%^20x^\" ^\r\n  -H ^\"accept: */*^\" ^\r\n  -b ^\"sid=a^%^2Fb^!; t=^\\^\"q^\\^\"^\" ^\r\n  -H ^\"referer: https://files.example/list^\" ^\r\n  -H ^\"user-agent: Mozilla/5.0 (X11)^\"";
        let older = r#"curl "https://files.example/get?a=1&b="%"20x" -H "User-Agent: Mozilla/5.0 (X11)" -H "Referer: https://files.example/list" -H "Cookie: sid=a"%"2Fb!; t=""q""""#;
        for text in [chrome, firefox, cmd, older] {
            // A box of one line makes spaces of the ends of the lines.
            for text in [text.to_owned(), text.replace("\r\n", "\n"), text.replace("\r\n", " ").replace('\n', " ")] {
                let l = link(&text);
                assert_eq!(l.url, url, "{text}");
                assert_eq!(own(&l), want, "{text}");
                let mut h = HeaderMap::new();
                l.sign_in.join(&url::Url::parse("https://cdn.example/").unwrap(), &mut h);
                assert_eq!(h[header::USER_AGENT], "Mozilla/5.0 (X11)");
                assert!(l.sign_in.is_secret());
            }
        }
    }

    /// Another host, another port, the same host without https, a name below it: none of them gets anything.
    #[test]
    fn it_goes_to_its_own_server_only() {
        let l = link("curl 'https://files.example/a' -b 'sid=1' -H 'authorization: Basic dTpw' -H 'referer: https://files.example/'");
        assert_eq!(own(&l).len(), 3);
        assert_eq!(sent(&l, "https://files.example:443/b").len(), 3);
        for url in [
            "http://files.example/a", "https://files.example:8443/a", "https://cdn.files.example/a", "https://example/a",
            "https://files.example.evil/a", "https://files.example@evil.example/a",
        ] {
            assert!(sent(&l, url).is_empty(), "{url}");
        }
    }

    #[test]
    fn only_a_sign_in_is_taken() {
        let l = link("curl 'https://h.example/a' -H 'authorization: Bearer key' -H 'x-api-key: key' -H 'origin: https://h.example'");
        assert!(l.sign_in.is_empty() && !l.sign_in.is_secret());
        let l = link("curl https://h.example/a?x=1&y=2 -b cookies.txt -o C:\\out.bin -H 'user-agent: M'");
        assert_eq!(l.url, "https://h.example/a?x=1&y=2");
        assert!(!l.sign_in.is_empty() && !l.sign_in.is_secret(), "no file is read");
        let l = link("curl.exe --url https://h.example/a -b 'a=1' -H 'cookie: b=2'");
        assert_eq!(own(&l), pairs(&[("cookie", "a=1; b=2")]));
        let l = link("curl 'http://h.example/a' -H 'referer: https://secret.example/page'");
        assert!(l.sign_in.is_empty(), "a page over https is not named without it");
        assert_eq!(own(&link("curl 'https://h.example/a' -b 'имя=значение'")), pairs(&[("cookie", "имя=значение")]));
        assert_eq!(own(&link(r"curl 'https://h.example/a' -b $'n=\ud83d\ude00'")), pairs(&[("cookie", "n=😀")]));
    }

    /// It is as good as the header, which goes before it, and the address is kept without it.
    #[test]
    fn a_password_in_the_address_is_a_sign_in() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let basic = |pair: &str| ("authorization".to_owned(), format!("Basic {}", STANDARD.encode(pair)));
        for (address, bare, pair) in [
            ("https://me:geheim@h.example/a?b=1#c", "https://h.example/a?b=1#c", "me:geheim"),
            ("http://me%40corp:gehe%3Aim%D0%B9@h.example:8080/a", "http://h.example:8080/a", "me@corp:gehe:imй"),
            ("HTTP://me:geh@eim@h.example/a", "http://h.example/a", "me:geh@eim"),
            ("https://geheim@h.example/a", "https://h.example/a", "geheim:"),
            ("https://:geheim@h.example/a", "https://h.example/a", ":geheim"),
        ] {
            let all = [link(&format!("curl '{address}'")), link(&format!("curl ^\"{address}^\"")), address.into()];
            for l in all {
                assert_eq!(l.url, bare);
                assert!(l.sign_in.is_secret() && !format!("{l:?}").contains("geh"), "{l:?}");
                assert_eq!(own(&l), [basic(pair)]);
                assert!(sent(&l, "https://other.example/a").is_empty());
            }
        }
        let l = link("curl 'https://me:geheim@h.example/a' -b 'sid=1' -H 'authorization: Basic dTpw'");
        assert_eq!((l.url.as_str(), own(&l)), ("https://h.example/a", pairs(&[("authorization", "Basic dTpw"), ("cookie", "sid=1")])));
        // None of these has one, and each stays as it was written.
        for plain in ["https://H.example/a@b", "https://h.example?to=me:pw@x", "https://evil.example\\@good.example/", "magnet:?dn=me:pw@x", "C:\\me:pw@x"] {
            let l = SignedLink::from(plain);
            assert!(l.url == plain && l.sign_in.is_empty(), "{plain}");
        }
    }

    #[test]
    fn what_cannot_be_used_says_why() {
        use CopiedTrouble::*;
        let powershell = "$session = New-Object Microsoft.PowerShell.Commands.WebRequestSession\n$session.Cookies.Add((New-Object System.Net.Cookie(\"a\", \"b\", \"/\", \"h\")))\nInvoke-WebRequest -UseBasicParsing -Uri \"https://h.example/a\"";
        for text in [powershell, "Invoke-WebRequest -Uri \"https://h/a\"", "fetch(\"https://h/a\", {\n", "await fetch('https://h/a')", "wget https://h/a"] {
            assert_eq!(trouble(text), OtherKind, "{text}");
        }
        assert_eq!(trouble("curl 'https://h/a' ;\ncurl 'https://h/b'"), Several);
        assert_eq!(trouble("curl ^\"https://h/a^\" &\r\ncurl ^\"https://h/b^\""), Several);
        assert_eq!(trouble("curl 'https://h/a' 'https://h/b'"), Several);
        for text in ["curl", "curl 'ftp://h/a'", "curl -H 'a: https://h/a'", "curl -o https://h/a", "curl 'file:///etc/passwd'"] {
            assert_eq!(trouble(text), NoAddress, "{text}");
        }
        for more in ["--data-raw 'a=1'", "-X POST", "-X 'DELETE'", "-F 'a=1'", "--json '{}'"] {
            assert_eq!(trouble(&format!("curl 'https://h/a' {more}")), SendsData, "{more}");
        }
        for text in ["curl 'https://h/a", "curl ^\"https://h/a", "curl 'https://h/a' -H", r"curl 'https://h/a' -b $'a=1\r\nHost: evil'", r"curl 'https://h/a' -b $'a=\ud83d'"] {
            assert_eq!(trouble(text), Broken, "{text}");
        }
        assert_eq!(trouble(&format!("curl 'https://h/{}'", "a".repeat(LONGEST))), Broken);
        for text in ["", "hello", "https://h/curl", "curly https://h/a", "wget is a program", "magnet:?xt=urn:btih:aa", "$sessions"] {
            assert_eq!(copied_request(text), None, "{text}");
        }
    }

    /// Nothing of it can be read out of what a log or a crash would say.
    #[test]
    fn a_text_made_of_it_says_nothing() {
        let l = link("curl 'https://h.example/a' -b 'sid=geheim' -H 'authorization: Basic geheim' -H 'referer: https://h.example/geheim' -H 'user-agent: geheim'");
        let source = crate::Source::Signed(l.clone());
        assert!(!format!("{l:?} {source:?} {l:#?}").contains("geheim"));
        let mut h = HeaderMap::new();
        l.sign_in.join(&url::Url::parse(&l.url).unwrap(), &mut h);
        h.remove(header::USER_AGENT);
        assert!(!format!("{h:?}").contains("geheim"), "{h:?}");
    }
}
