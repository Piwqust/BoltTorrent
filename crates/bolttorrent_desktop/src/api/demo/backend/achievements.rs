//! `AchievementsApi` of the demo.

use super::*;

impl AchievementsApi for DemoCalls {
    fn list(&self) -> Call<Vec<AwardState>> {
        self.now(|s| Ok(s.achievements()))
    }

    fn seen(&self, _awards: Vec<Award>) -> Call<()> {
        ready(Ok(()))
    }

    fn opened(&self) -> Call<()> {
        ready(Ok(()))
    }
}
