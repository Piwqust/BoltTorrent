//! `AchievementsApi` over the services.

use super::*;

impl AchievementsApi for LiveCalls {
    fn list(&self) -> Call<Vec<AwardState>> {
        self.call(async move |s| Ok(s.achievements()))
    }

    fn seen(&self, awards: Vec<Award>) -> Call<()> {
        self.call(async move |s| s.achievements_seen(&awards))
    }

    fn opened(&self) -> Call<()> {
        self.call(async move |s| {
            s.achievements_opened();
            Ok(())
        })
    }
}
