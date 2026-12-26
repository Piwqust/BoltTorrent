//! `AlertsApi` over the services.

use super::*;

impl AlertsApi for LiveCalls {
    fn settings(&self) -> Call<Alerts> {
        self.call(async move |s| Ok(s.alerts()))
    }

    fn set_settings(&self, alerts: Alerts, password: Option<String>) -> Call<()> {
        self.call(async move |s| s.set_alerts(alerts, password))
    }

    fn send_test_mail(&self, mail: Mail, password: Option<String>) -> Call<String> {
        self.call(async move |s| s.send_test_mail(mail, password).await)
    }

    fn tell(&self, text: String) {
        self.services.tell("BoltTorrent", text);
    }
}
