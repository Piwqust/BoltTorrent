//! The achievements.

use super::{Award, AwardState, Call};

pub trait AchievementsApi: Send + Sync + 'static {
    /// Every achievement with its progress and unlock date, in the catalogue's order.
    fn list(&self) -> Call<Vec<AwardState>>;
    /// The window has shown the toasts of these unlocks.
    fn seen(&self, awards: Vec<Award>) -> Call<()>;
    /// The gallery was opened (one of the secrets waits for that on a certain day).
    fn opened(&self) -> Call<()>;
}
