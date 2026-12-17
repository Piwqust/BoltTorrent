//! The row menu (`rowMenu` of List.tsx) and the choices of the two selects, as data: what each
//! entry says and does. Tablo's list draws them in its own popup (Menu.tsx), the Classic table
//! in a gpui-component menu; both run the picked one through `actions::run_row`, which applies
//! it to every picked row when the clicked row is one of them.

use crate::{
    api::{ContentHint, Kind, StateName, Torrent},
    i18n::L,
    model::{Filter, SortKey},
    theme::glyph,
};

use super::sort::{filter_label_in, sort_label, sorts, starts};

/// What a torrent command does. The row menu offers most of them; the rest (`CopyHash`,
/// `QueueBottom`) come from Classic's menu bar, the palette and the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAct {
    /// The menu says which of the two it is when it opens, and the click does that one, also
    /// when the torrent has changed under the open menu.
    Pause,
    Resume,
    Details,
    OpenFolder,
    Check,
    SaveTorrent,
    AddPeers,
    Options,
    /// The name the list shows: the Options tab with its box in focus.
    Rename,
    Force,
    CopyMagnet,
    MoveFiles,
    QueueUp,
    QueueDown,
    QueueTop,
    Remove,
    /// Ask every tracker now.
    Announce,
    CopyName,
    CopyHash,
    /// Category, tags and limits of all the targets in one dialog.
    Edit,
    /// The whole torrent as a playlist in the owner's player.
    Play,
    SuperSeed,
    /// Air: seed from the folder the files were moved to by hand.
    Relocate,
    QueueBottom,
    /// Opens the two piece-order toggles below (`order_menu`): Tablo's menu shows them in
    /// its place, Classic's as a submenu.
    PieceOrder,
    /// qBittorrent's "Download in sequential order".
    Sequential,
    /// qBittorrent's "Download first and last pieces first".
    FirstLast,
    /// Opens "Copy ›" (`copy_menu`): Tablo's menu shows it in its place, Classic's as a
    /// submenu.
    CopyMenu,
    /// The comment of the .torrent.
    CopyComment,
    /// Where the torrent's content is on disk (qBittorrent's "Copy content path").
    CopyPath,
    /// The BEP 52 info hash of a v2 or hybrid torrent.
    CopyHashV2,
}

/// "Copy ›" (qBittorrent 5.3): name, info hashes v1 and v2, magnet link, comment, content
/// path. "Info hash v2" works only for a v2 or hybrid torrent (BEP 52).
pub fn copy_menu(t: &Torrent) -> Vec<Entry> {
    vec![
        hinted(
            L("Name", "Название"),
            glyph::COPY,
            RowAct::CopyName,
            "Ctrl+C",
        ),
        Entry::Item(row(
            L("Info hash v1", "Инфо-хеш v1"),
            glyph::HASH,
            RowAct::CopyHash,
        )),
        Entry::Item(Item {
            disabled: t.info_hash_v2.is_none(),
            ..row(
                L("Info hash v2", "Инфо-хеш v2"),
                glyph::HASH,
                RowAct::CopyHashV2,
            )
        }),
        hinted(
            L("Magnet link", "Magnet-ссылка"),
            glyph::MAGNET,
            RowAct::CopyMagnet,
            "Ctrl+Shift+C",
        ),
        Entry::Item(row(
            L("Comment", "Комментарий"),
            glyph::COMMENT,
            RowAct::CopyComment,
        )),
        Entry::Item(row(
            L("Content path", "Путь к содержимому"),
            glyph::PATH,
            RowAct::CopyPath,
        )),
    ]
}

/// The piece order is for downloads that still fetch something.
pub fn can_order(t: &Torrent) -> bool {
    t.kind == Kind::Intake && !t.finished
}

pub fn sequential_label() -> &'static str {
    L("Download in sequential order", "Качать по порядку")
}

pub fn first_last_label() -> &'static str {
    L(
        "Download first and last pieces first",
        "Сначала начало и конец файлов",
    )
}

/// The two toggles of "Download order", ticked when on.
pub fn order_menu(t: &Torrent) -> Vec<Entry> {
    let toggle = |label: &str, on: bool, act: RowAct| {
        Entry::Item(Item {
            glyph: None,
            on,
            ..row(label, glyph::ORDER, act)
        })
    };
    vec![
        toggle(sequential_label(), t.sequential, RowAct::Sequential),
        toggle(first_last_label(), t.first_last_pieces, RowAct::FirstLast),
    ]
}

/// Whether a torrent has something to play in the owner's player now.
pub fn playable(t: &Torrent) -> bool {
    matches!(t.content, ContentHint::Video | ContentHint::Audio)
        && (t.kind == Kind::Air || t.progress_bytes > 0)
}

/// Super seeding is for torrents that are complete: Air's, and downloads once finished.
pub fn can_super_seed(t: &Torrent) -> bool {
    t.kind == Kind::Air || t.finished
}

/// Force start jumps the queue, and Air never waits in one.
pub fn can_force(t: &Torrent) -> bool {
    t.kind == Kind::Intake
}

/// The category filter of the list (`cat` of List.tsx): local to the list, like there.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Cat {
    #[default]
    All,
    None,
    Named(String),
    /// A line of the tracker filter (qBittorrent's), under the categories in the same select.
    Tracker(super::find::TrackerFilter),
}

impl Cat {
    pub fn passes(&self, t: &Torrent) -> bool {
        match self {
            Cat::All => true,
            Cat::None => t.category.is_none(),
            Cat::Named(c) => t.category.as_deref() == Some(c.as_str()),
            Cat::Tracker(f) => f.passes(t),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Cat::All => L("All categories", "Все категории").to_owned(),
            Cat::None => L("No category", "Без категории").to_owned(),
            Cat::Named(c) => c.clone(),
            Cat::Tracker(f) => f.label(),
        }
    }
}

/// What a popup entry does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Row(RowAct),
    Sort(SortKey),
    Cat(Cat),
    Filter(Filter),
}

/// One line of the popup (`MenuItem` of Menu.tsx); `on` marks the chosen value of a select.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    pub glyph: Option<char>,
    pub hint: Option<&'static str>,
    /// A filter's count, faint on the right as on its chip.
    pub count: Option<usize>,
    pub danger: bool,
    pub disabled: bool,
    pub on: bool,
    pub pick: Pick,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Sep,
    Item(Item),
}

impl Entry {
    pub fn item(&self) -> Option<&Item> {
        match self {
            Entry::Item(i) if !i.disabled => Some(i),
            _ => None,
        }
    }
}

fn row(label: &str, g: char, act: RowAct) -> Item {
    Item {
        label: label.to_owned(),
        glyph: Some(g),
        hint: None,
        count: None,
        danger: false,
        disabled: false,
        on: false,
        pick: Pick::Row(act),
    }
}

fn hinted(label: &str, g: char, act: RowAct, hint: &'static str) -> Entry {
    Entry::Item(Item {
        hint: Some(hint),
        ..row(label, g, act)
    })
}

/// The label of the pause entry: what it will do to this torrent.
pub fn pause_label(t: &Torrent) -> &'static str {
    if starts(t) {
        if t.state == StateName::Error {
            L("Try again", "Попробовать ещё раз")
        } else if t.state == StateName::Done {
            L("Keep seeding, no limit", "Раздавать дальше, без предела")
        } else if t.kind == Kind::Intake && t.finished {
            // Tablo's panel opens the folder of a finished download with its wide button and
            // leaves seeding again to this line (round 13).
            L("Resume seeding", "Продолжить раздачу")
        } else {
            L("Resume", "Продолжить")
        }
    } else {
        L("Pause", "Пауза")
    }
}

pub fn force_label(t: &Torrent) -> &'static str {
    if t.forced {
        L("Back to the queue", "Вернуть в очередь")
    } else {
        L("Force start", "Запустить вне очереди")
    }
}

pub fn super_seed_label(t: &Torrent) -> &'static str {
    if t.super_seeding {
        L("Stop super seeding", "Выключить суперсид")
    } else {
        L("Start super seeding", "Включить суперсид")
    }
}

/// The menu of a row: what is done to the torrent first, then where to look at it, what to
/// copy, where its files are, its place in the queue, and removing it last. Shortcuts are the
/// window's (`actions::bind_keys`); a command picked on one of several picked rows applies to
/// all of them.
pub fn row_menu(t: &Torrent, kind: Kind) -> Vec<Entry> {
    let start = starts(t);
    let mut items = vec![
        hinted(
            pause_label(t),
            if start { glyph::PLAY } else { glyph::PAUSE },
            if start { RowAct::Resume } else { RowAct::Pause },
            L("Space", "Пробел"),
        ),
        hinted(
            L("Check files", "Проверить файлы"),
            glyph::RECHECK,
            RowAct::Check,
            "Ctrl+Shift+R",
        ),
        hinted(
            L("Announce now", "Обновить трекеры"),
            glyph::ANNOUNCE,
            RowAct::Announce,
            "Ctrl+Shift+U",
        ),
        Entry::Sep,
        hinted(
            L("Details", "Подробнее"),
            glyph::INFO,
            RowAct::Details,
            "Enter",
        ),
        hinted(
            L("Category, tags, limits…", "Категория, метки, пределы…"),
            glyph::EDIT,
            RowAct::Edit,
            "Alt+Enter",
        ),
        hinted(
            L("Rename…", "Переименовать…"),
            glyph::RENAME,
            RowAct::Rename,
            "F2",
        ),
        hinted(
            L("Open folder", "Открыть папку"),
            glyph::FOLDER_OPEN,
            RowAct::OpenFolder,
            "Ctrl+E",
        ),
    ];
    if can_force(t) {
        let force = hinted(
            force_label(t),
            glyph::FORCE,
            RowAct::Force,
            "Ctrl+Shift+F",
        );
        items.insert(1, force);
    }
    if playable(t) {
        items.push(Entry::Item(row(
            L("Play in your player", "Смотреть в плеере"),
            glyph::PLAYER,
            RowAct::Play,
        )));
    }
    items.extend([
        Entry::Sep,
        hinted(L("Copy", "Скопировать"), glyph::COPY, RowAct::CopyMenu, "›"),
        hinted(
            L("Save .torrent…", "Сохранить .torrent…"),
            glyph::SAVE,
            RowAct::SaveTorrent,
            "Ctrl+S",
        ),
        Entry::Sep,
    ]);
    items.push(Entry::Item(if kind == Kind::Intake {
        row(
            L("Move files…", "Перенести файлы…"),
            glyph::MOVE,
            RowAct::MoveFiles,
        )
    } else {
        row(
            L("Set location…", "Указать новое место…"),
            glyph::PLACE,
            RowAct::Relocate,
        )
    }));
    items.push(Entry::Item(row(
        L("Add peers…", "Добавить пиров…"),
        glyph::ADD_PEER,
        RowAct::AddPeers,
    )));
    if can_super_seed(t) {
        items.push(Entry::Item(row(
            super_seed_label(t),
            glyph::SUPER_SEED,
            RowAct::SuperSeed,
        )));
    }
    if can_order(t) {
        items.push(hinted(
            L("Download order", "Порядок загрузки"),
            glyph::ORDER,
            RowAct::PieceOrder,
            "›",
        ));
    }
    if kind == Kind::Intake && !t.finished && t.queue_pos.is_some() {
        items.push(Entry::Sep);
        items.push(Entry::Item(Item {
            hint: Some("Alt+↑"),
            disabled: t.queue_pos == Some(0),
            ..row(
                L("Move up in queue", "Выше в очереди"),
                glyph::QUEUE_UP,
                RowAct::QueueUp,
            )
        }));
        items.push(Entry::Item(Item {
            hint: Some("Alt+↓"),
            ..row(
                L("Move down in queue", "Ниже в очереди"),
                glyph::QUEUE_DOWN,
                RowAct::QueueDown,
            )
        }));
        items.push(Entry::Item(Item {
            hint: Some("Alt+Home"),
            disabled: t.queue_pos == Some(0),
            ..row(
                L("Move to top of queue", "Первой в очереди"),
                glyph::QUEUE_TOP,
                RowAct::QueueTop,
            )
        }));
    }
    items.push(Entry::Sep);
    items.push(Entry::Item(Item {
        hint: Some("Del"),
        danger: true,
        ..row(
            if kind == Kind::Air {
                L("Remove from Air…", "Убрать из Эфира…")
            } else {
                L("Remove or delete…", "Убрать или удалить…")
            },
            glyph::DELETE,
            RowAct::Remove,
        )
    }));
    items
}

fn choice(label: String, on: bool, pick: Pick) -> Entry {
    Entry::Item(Item {
        label,
        glyph: None,
        hint: None,
        count: None,
        danger: false,
        disabled: false,
        on,
        pick,
    })
}

/// The filters a narrow header has no room for as chips (`chips` from the first hidden one),
/// with their counts.
pub fn filter_menu(scope: Option<Kind>, chips: &[(Filter, usize)], current: Filter) -> Vec<Entry> {
    chips
        .iter()
        .map(|&(f, n)| {
            Entry::Item(Item {
                label: filter_label_in(scope, f).to_owned(),
                glyph: None,
                hint: None,
                count: Some(n),
                danger: false,
                disabled: false,
                on: f == current,
                pick: Pick::Filter(f),
            })
        })
        .collect()
}

/// The choices of the sort select.
pub fn sort_menu(kind: Kind, current: SortKey) -> Vec<Entry> {
    sorts(kind)
        .into_iter()
        .map(|k| choice(sort_label(k).to_owned(), k == current, Pick::Sort(k)))
        .collect()
}

/// The choices of the category select: all, each category, none; then the tracker filter's
/// lines with their counts (`find::tracker_groups`), when a torrent has a tracker.
pub fn cat_menu(
    cats: &[String],
    current: &Cat,
    trackers: &[(super::find::TrackerFilter, usize)],
) -> Vec<Entry> {
    let mut v = vec![choice(
        Cat::All.label(),
        *current == Cat::All,
        Pick::Cat(Cat::All),
    )];
    for c in cats {
        let cat = Cat::Named(c.clone());
        v.push(choice(c.clone(), *current == cat, Pick::Cat(cat)));
    }
    v.push(choice(
        Cat::None.label(),
        *current == Cat::None,
        Pick::Cat(Cat::None),
    ));
    if !trackers.is_empty() {
        v.push(Entry::Sep);
        for (f, n) in trackers {
            let cat = Cat::Tracker(f.clone());
            v.push(Entry::Item(Item {
                count: Some(*n),
                ..match choice(f.label(), *current == cat, Pick::Cat(cat)) {
                    Entry::Item(i) => i,
                    Entry::Sep => unreachable!("a choice is an item"),
                }
            }));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        i18n::{Lang, TEST_LOCK, set_lang},
        views::list::sort::tests::torrent,
    };

    fn labels(v: &[Entry]) -> Vec<String> {
        v.iter()
            .map(|e| match e {
                Entry::Sep => "—".to_owned(),
                Entry::Item(i) => i.label.clone(),
            })
            .collect()
    }

    fn item(menu: &[Entry], act: RowAct) -> Option<&Item> {
        menu.iter().find_map(|e| match e {
            Entry::Item(i) if i.pick == Pick::Row(act) => Some(i),
            _ => None,
        })
    }

    #[test]
    fn air_menu_has_no_queue_and_removes_from_air() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = torrent("x", Kind::Air, StateName::Seeding);
        t.content = ContentHint::Video;
        let got = labels(&row_menu(&t, Kind::Air));
        assert_eq!(
            got,
            [
                "Pause",
                "Check files",
                "Announce now",
                "—",
                "Details",
                "Category, tags, limits…",
                "Rename…",
                "Open folder",
                "Play in your player",
                "—",
                "Copy",
                "Save .torrent…",
                "—",
                "Set location…",
                "Add peers…",
                "Start super seeding",
                "—",
                "Remove from Air…",
            ]
        );
    }

    #[test]
    fn intake_menu_moves_files_and_in_the_queue() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = torrent("x", Kind::Intake, StateName::Queued);
        t.queue_pos = Some(0);
        let menu = row_menu(&t, Kind::Intake);
        let got = labels(&menu);
        assert_eq!(got[..2], ["Pause", "Force start"]);
        assert!(got.contains(&"Move files…".to_owned()));
        assert!(!got.contains(&"Set location…".to_owned()));
        assert!(got.contains(&"Move to top of queue".to_owned()));
        assert!(
            !got.contains(&"Play in your player".to_owned()),
            "nothing to play before a byte came in"
        );
        assert!(
            !got.contains(&"Start super seeding".to_owned()),
            "super seeding waits for the download to finish"
        );
        assert_eq!(got.last().unwrap(), "Remove or delete…");
        let up = item(&menu, RowAct::QueueUp).unwrap();
        assert!(up.disabled, "the first in line cannot move up");
        assert!(item(&menu, RowAct::QueueTop).unwrap().disabled);
        let mut done = torrent("d", Kind::Intake, StateName::Done);
        done.finished = true;
        done.super_seeding = true;
        let got = labels(&row_menu(&done, Kind::Intake));
        assert_eq!(got[0], "Keep seeding, no limit");
        // A finished download paused by hand: «⋯» is where seeding starts again, as Tablo's
        // panel opens the folder with its wide button.
        let mut stood = torrent("s", Kind::Intake, StateName::Paused);
        stood.finished = true;
        assert_eq!(labels(&row_menu(&stood, Kind::Intake))[0], "Resume seeding");
        let air = torrent("a", Kind::Air, StateName::Paused);
        assert_eq!(labels(&row_menu(&air, Kind::Air))[0], "Resume");
        assert!(!got.contains(&"Move up in queue".to_owned()));
        assert!(got.contains(&"Stop super seeding".to_owned()));
        assert!(
            !got.contains(&"Download order".to_owned()),
            "nothing left to fetch, no order to choose"
        );
    }

    #[test]
    fn download_order_opens_two_ticked_toggles_for_downloads_only() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = torrent("x", Kind::Intake, StateName::Downloading);
        t.queue_pos = Some(1);
        let menu = row_menu(&t, Kind::Intake);
        assert!(item(&menu, RowAct::PieceOrder).is_some());
        t.sequential = true;
        let order = order_menu(&t);
        assert_eq!(
            labels(&order),
            [
                "Download in sequential order",
                "Download first and last pieces first"
            ]
        );
        assert!(item(&order, RowAct::Sequential).unwrap().on);
        assert!(!item(&order, RowAct::FirstLast).unwrap().on);
        assert!(
            item(&order, RowAct::Sequential).unwrap().glyph.is_none(),
            "a tick, not an icon"
        );
        let air = torrent("a", Kind::Air, StateName::Seeding);
        assert!(item(&row_menu(&air, Kind::Air), RowAct::PieceOrder).is_none());
    }

    #[test]
    fn every_command_with_a_key_says_which() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = torrent("x", Kind::Intake, StateName::Downloading);
        t.queue_pos = Some(2);
        let mut menu = row_menu(&t, Kind::Intake);
        menu.extend(copy_menu(&t));
        for (act, key) in [
            (RowAct::Pause, "Space"),
            (RowAct::Force, "Ctrl+Shift+F"),
            (RowAct::Check, "Ctrl+Shift+R"),
            (RowAct::Announce, "Ctrl+Shift+U"),
            (RowAct::Details, "Enter"),
            (RowAct::Edit, "Alt+Enter"),
            (RowAct::Rename, "F2"),
            (RowAct::OpenFolder, "Ctrl+E"),
            (RowAct::CopyName, "Ctrl+C"),
            (RowAct::CopyMagnet, "Ctrl+Shift+C"),
            (RowAct::SaveTorrent, "Ctrl+S"),
            (RowAct::QueueUp, "Alt+↑"),
            (RowAct::QueueDown, "Alt+↓"),
            (RowAct::QueueTop, "Alt+Home"),
            (RowAct::Remove, "Del"),
        ] {
            assert_eq!(item(&menu, act).and_then(|i| i.hint), Some(key), "{act:?}");
            // A hint with a modifier names a key the window binds.
            if key.contains('+') && !key.starts_with("Alt+↑") && !key.starts_with("Alt+↓") {
                assert!(
                    super::super::actions::KEYS
                        .iter()
                        .any(|(_, shown)| *shown == key),
                    "{key} is not bound"
                );
            }
        }
    }

    #[test]
    fn the_menu_fits_a_short_window() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::Ru);
        // The longest menu: a queued download that plays and seeds.
        let mut t = torrent("x", Kind::Intake, StateName::Queued);
        t.queue_pos = Some(3);
        t.content = ContentHint::Video;
        t.progress_bytes = 10;
        let menu = row_menu(&t, Kind::Intake);
        let items = menu.iter().filter(|e| matches!(e, Entry::Item(_))).count();
        let seps = menu.len() - items;
        // 30 px a line, 9 a separator, 8 of padding: under 960×640 with room to spare. (The
        // piece order is one line that opens its two toggles, not two lines here.)
        assert!(
            items * 30 + seps * 9 + 8 <= 610,
            "{items} lines, {seps} separators"
        );
        set_lang(Lang::En);
    }

    #[test]
    fn copy_opens_name_hash_magnet_comment_and_path() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let t = torrent("x", Kind::Intake, StateName::Seeding);
        assert_eq!(
            item(&row_menu(&t, Kind::Intake), RowAct::CopyMenu).and_then(|i| i.hint),
            Some("›")
        );
        assert_eq!(
            labels(&copy_menu(&t)),
            [
                "Name",
                "Info hash v1",
                "Info hash v2",
                "Magnet link",
                "Comment",
                "Content path"
            ]
        );
        // The v2 hash only for a v2 or hybrid torrent.
        assert!(item(&copy_menu(&t), RowAct::CopyHashV2).unwrap().disabled);
        let mut v2 = t.clone();
        v2.info_hash_v2 = Some("ab".repeat(32));
        assert!(!item(&copy_menu(&v2), RowAct::CopyHashV2).unwrap().disabled);
    }

    #[test]
    fn selects_mark_the_current_choice() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let s = sort_menu(Kind::Air, SortKey::Name);
        assert_eq!(s.len(), 6);
        assert!(matches!(&s[1], Entry::Item(i) if i.on));
        let c = cat_menu(&["Linux".to_owned()], &Cat::None, &[]);
        assert_eq!(labels(&c), ["All categories", "Linux", "No category"]);
        assert!(matches!(&c[2], Entry::Item(i) if i.on));
        // The tracker filter follows the categories, with its counts.
        use crate::views::list::find::TrackerFilter;
        let picked = Cat::Tracker(TrackerFilter::Site("example.net".into()));
        let c = cat_menu(
            &[],
            &picked,
            &[
                (TrackerFilter::Trackerless, 1),
                (TrackerFilter::Site("example.net".into()), 3),
            ],
        );
        assert_eq!(
            labels(&c),
            ["All categories", "No category", "—", "Trackerless", "example.net"]
        );
        assert!(matches!(&c[4], Entry::Item(i) if i.on && i.count == Some(3)));
    }
}
