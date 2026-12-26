//! `AlertsApi` of the demo.

use super::*;

impl AlertsApi for DemoCalls {
    fn settings(&self) -> Call<Alerts> {
        self.now(|s| Ok(s.alerts.clone()))
    }

    fn set_settings(&self, alerts: Alerts, password: Option<String>) -> Call<()> {
        self.now(move |s| {
            let keep = s.alerts.mail.password.clone();
            s.alerts = alerts;
            s.alerts.mail.password = match password {
                Some(p) if p.is_empty() => None,
                Some(_) => Some(String::new()),
                None => keep,
            };
            Ok(())
        })
    }

    fn send_test_mail(&self, mail: Mail, _password: Option<String>) -> Call<String> {
        self.later(900, move |_| {
            if mail.server.trim().is_empty() {
                bail!("Write the SMTP server, for example smtp.gmail.com");
            }
            Ok(mail
                .to
                .split([',', ';'])
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(", "))
        })
    }
}
