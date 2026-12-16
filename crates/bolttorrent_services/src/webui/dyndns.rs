//! Dynamic DNS, as qBittorrent does it: every 30 minutes the public IPv4 address is looked up
//! (checkip.dyndns.org) and, when it changed, sent to DynDNS or No-IP. Over the regular
//! network with the app's HTTP client, never through Air.

use std::{sync::Arc, time::Duration};

use super::settings::{DynDnsService, WebUiSettings};
use crate::state::AppState;

const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
const CHECK_URL: &str = "http://checkip.dyndns.org/";

/// The address in checkip's answer: `Current IP Address: 1.2.3.4`.
pub fn parse_checkip(body: &str) -> Option<std::net::Ipv4Addr> {
    let rest = body.split("Current IP Address:").nth(1)?;
    let ip: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    ip.parse().ok()
}

pub fn update_url(settings: &WebUiSettings, ip: &str) -> String {
    let host = match settings.dyndns_service {
        DynDnsService::DynDns => "members.dyndns.org",
        DynDnsService::NoIp => "dynupdate.no-ip.com",
    };
    let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    format!(
        "https://{host}/nic/update?hostname={}&myip={}",
        enc(&settings.dyndns_domain),
        enc(ip)
    )
}

/// What the service's answer means; Ok(()) for `good` and `nochg`.
pub fn check_answer(body: &str) -> Result<(), String> {
    let code = body.split_whitespace().next().unwrap_or("");
    match code {
        "good" | "nochg" => Ok(()),
        "badauth" => Err("Wrong user name or password".into()),
        "nohost" | "notfqdn" => Err("The domain is not registered with this account".into()),
        "!donator" => Err("This option needs a paid account".into()),
        "abuse" => Err("The account is blocked for abuse".into()),
        "badagent" => Err("The service refused this client".into()),
        "911" | "dnserr" => Err("The service has a problem; it will be tried again".into()),
        other => Err(format!("Unexpected answer: {other}")),
    }
}

async fn once(state: &Arc<AppState>, last_ip: &mut Option<String>) -> Result<(), String> {
    let settings = state.webui.settings.lock().clone();
    let body = state
        .http
        .get(CHECK_URL)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Could not look up the public address: {e}"))?
        .text()
        .await
        .map_err(|e| format!("{e}"))?;
    let ip = parse_checkip(&body)
        .ok_or_else(|| "The public address lookup gave no address".to_owned())?
        .to_string();
    if last_ip.as_deref() == Some(ip.as_str()) {
        return Ok(());
    }
    let password = settings
        .dyndns_password_plain()
        .map_err(|e| format!("{e:#}"))?;
    let answer = state
        .http
        .get(update_url(&settings, &ip))
        .basic_auth(&settings.dyndns_username, Some(&password))
        .header(
            reqwest::header::USER_AGENT,
            format!("BoltTorrent/{}", env!("CARGO_PKG_VERSION")),
        )
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Could not reach the service: {e}"))?
        .text()
        .await
        .map_err(|e| format!("{e}"))?;
    check_answer(&answer)?;
    tracing::info!("Dynamic DNS: {} → {ip}", settings.dyndns_domain);
    {
        let mut st = state.webui.status.lock();
        st.dyndns_ip = Some(ip.clone());
        st.dyndns_unix = Some(super::qb::unix_now());
    }
    *last_ip = Some(ip);
    Ok(())
}

pub async fn run(state: Arc<AppState>) {
    let mut last_ip: Option<String> = None;
    let mut last_key = None;
    loop {
        let settings = state.webui.settings.lock().clone();
        let key = (
            settings.dyndns_service,
            settings.dyndns_domain.clone(),
            settings.dyndns_username.clone(),
        );
        if last_key.as_ref() != Some(&key) {
            // a new domain or account is updated at once
            last_ip = None;
            last_key = Some(key);
        }
        if settings.enabled && settings.dyndns_enabled && !settings.dyndns_domain.is_empty() {
            let r = once(&state, &mut last_ip).await;
            state.webui.status.lock().dyndns_error = r.as_ref().err().cloned();
            if let Err(e) = r {
                tracing::warn!("Dynamic DNS: {e}");
            }
            tokio::time::sleep(CHECK_EVERY).await;
        } else {
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_answers() {
        assert_eq!(
            parse_checkip("<html><body>Current IP Address: 203.0.113.7</body></html>"),
            Some("203.0.113.7".parse().unwrap())
        );
        assert_eq!(parse_checkip("nothing"), None);
        assert!(check_answer("good 203.0.113.7").is_ok());
        assert!(check_answer("nochg 203.0.113.7").is_ok());
        assert!(check_answer("badauth").is_err());
        let s = WebUiSettings {
            dyndns_domain: "me.example.org".into(),
            dyndns_service: DynDnsService::NoIp,
            ..Default::default()
        };
        assert_eq!(
            update_url(&s, "1.2.3.4"),
            "https://dynupdate.no-ip.com/nic/update?hostname=me.example.org&myip=1.2.3.4"
        );
    }
}
