//! A download in manual mode that is filed under a category stays where it is, also when the category has a folder of its
//! own. Somebody who made the category for that folder takes it for a fault (issue #208): a toast says that the files
//! stay, and moves them at a press.

use std::{path::{Path, PathBuf}, rc::Rc};

use gpui_kit::{Context, Entity};

use crate::{
    api::{Category, EngineSettings, Kind, Torrent},
    i18n::{L, Lf},
    model::{AppModel, ToastAction, ToastTone},
    views::details::lies_in,
};

const TOPIC: &str = "category-folder";

/// The folder of `category` or of a parent of it, and those of `list` that neither are in it nor go there by themselves.
/// `for_all`: there is a folder for finished downloads.
fn left_out(list: &[Torrent], category: &str, known: &[Category], for_all: bool) -> Option<(PathBuf, Vec<String>)> {
    let own: Vec<_> = known.iter().map(Category::to_core).collect();
    let to = bolttorrent_core::adding::category_folder(&own, category, None)?;
    // Finished, it goes there instead of into the folder for all finished downloads.
    let goes_by_itself = |t: &Torrent| {
        t.auto_tmm || !t.finished && (for_all || t.final_folder.as_deref().is_some_and(|f| Path::new(f) == to))
    };
    let left = |t: &&Torrent| {
        t.kind == Kind::Intake && t.direct.is_none() && !t.folder_by_hand && !goes_by_itself(t) && !lies_in(t, &to)
    };
    let left: Vec<String> = list.iter().filter(left).map(|t| t.info_hash.clone()).collect();
    (!left.is_empty()).then_some((to, left))
}

/// Call as `list` is filed under `category` or under none, with the torrents as they were.
pub(crate) fn offer<V: 'static>(model: &Entity<AppModel>, list: &[Torrent], category: Option<&str>, cx: &mut Context<V>) {
    model.update(cx, |m, cx| {
        // What was offered before may be of a category they are not in any more.
        m.dismiss_topic(TOPIC, cx);
        let Some(category) = category else { return };
        let left = |s: &EngineSettings| left_out(list, category, &s.categories, s.move_completed_to.is_some());
        let Some((to, hashes)) = m.snap.as_deref().and_then(|s| left(&s.settings)) else { return };
        let to = to.display().to_string();
        let text = Lf!(
            "The files stay where they are. The category “{category}” has a folder of its own: {to}",
            "Файлы остались на месте. У\u{a0}категории «{category}» есть своя папка: {to}",
        );
        let category = category.to_owned();
        let run = move |m: &mut AppModel, cx: &mut Context<AppModel>| {
            // Those filed elsewhere since then, by whatever way, stay where they are.
            let is_in = |h: &&String| m.torrent(h).is_some_and(|t| t.category.as_ref() == Some(&category));
            let hashes: Vec<String> = hashes.iter().filter(is_in).cloned().collect();
            if hashes.is_empty() {
                return;
            }
            let (model, to) = (cx.entity(), to.clone());
            cx.spawn(async move |_, cx| crate::views::dialogs::move_to(&model, hashes, to, cx).await).detach();
        };
        let action = ToastAction { label: L("Move there", "Перенести туда").to_owned(), run: Rc::new(run) };
        m.toast_instead(TOPIC, text, ToastTone::Info, Some(12), Some(action), cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::StateName, views::list::sort::tests::torrent};

    #[test]
    fn only_those_that_stay_behind_are_offered() {
        let known = [Category::new("Films", Some("E:\\Films".into())), Category::new("Films/Old", None), Category::new("Plain", None)];
        let left = |t: &Torrent, category: &str, for_all: bool| {
            left_out(std::slice::from_ref(t), category, &known, for_all).map(|(to, _)| to)
        };
        let like = |change: fn(&mut Torrent)| {
            let mut t = torrent("One", Kind::Intake, StateName::Seeding);
            (t.folder, t.root, t.finished) = ("D:\\Downloads\\One".into(), Some("One".into()), true);
            change(&mut t);
            t
        };
        let one = like(|_| ());
        assert_eq!(left(&one, "Films", false), Some("E:\\Films".into()));
        assert_eq!(left(&one, "Films/Old", false), Some(Path::new("E:\\Films").join("Old")));
        assert_eq!(left(&one, "Plain", false), None);
        let there: [fn(&mut Torrent); 5] = [
            |t| t.folder = "E:\\Films\\One".into(),
            |t| t.auto_tmm = true,
            |t| t.folder_by_hand = true,
            |t| t.kind = Kind::Air,
            |t| (t.finished, t.final_folder) = (false, Some("E:\\Films".into())),
        ];
        for change in there {
            assert_eq!(left(&like(change), "Films", false), None);
        }
        // With a folder for finished downloads it goes to that of its category by itself, once it is complete.
        let half = like(|t| t.finished = false);
        assert!(left(&half, "Films", false).is_some());
        assert_eq!(left(&half, "Films", true), None);
        assert!(left(&one, "Films", true).is_some());
    }
}
