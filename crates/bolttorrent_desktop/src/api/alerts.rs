//! Notifications, sounds, e-mail and the programs run at an event.

use super::{Alerts, Call, Mail};

pub trait AlertsApi: Send + Sync + 'static {
    /// The password of the e-mail settings only says whether one is saved (`Some("")`).
    fn settings(&self) -> Call<Alerts>;
    /// `password`: Some(new) replaces the saved SMTP password (empty removes it), None keeps it.
    fn set_settings(&self, alerts: Alerts, password: Option<String>) -> Call<()>;
    /// Sends a test e-mail with these settings (`password` as in `set_alerts`); returns to whom.
    fn send_test_mail(&self, mail: Mail, password: Option<String>) -> Call<String>;
    /// A notification of the system, in the window's own words.
    fn tell(&self, _text: String) {}
}
