//! Sample data for pictures of every screen (`--shot --screen <name>`): the numbers of the
//! concept (113 MB, 37 seeds, 1.8 MB of data, qBittorrent before), nothing read from the computer.
//! The names follow the concept board's order; `SCREENS` lists them with their flows.md codes.

use std::path::PathBuf;

use bolttorrent_setup::{
    Action, Options, SetupError,
    plan::Step,
    run::Event,
    state::{DataSummary, Status},
};

use super::state::{Problem, Screen, State};

/// The version the sample setup carries: this one.
const OURS: &str = concat!(env!("CARGO_PKG_VERSION"), "+b5621ea");

/// (name, flows.md code, what it shows).
pub const SCREENS: &[(&str, &str, &str)] = &[
    ("welcome", "I1", "Установка одним щелчком"),
    ("options", "I2", "Параметры"),
    ("ask", "I3", "BoltTorrent открыт (обновление поверх)"),
    ("closing", "I3·", "Закрываем BoltTorrent"),
    ("progress", "I4", "Установка идёт"),
    ("stop", "I4b", "Остановить установку?"),
    ("done", "I5", "Готово"),
    ("done-assoc", "I5·", "Готово, но Windows оставила .torrent за другой программой"),
    ("updated", "I5u", "Обновлено"),
    ("maintenance", "M1", "Обслуживание"),
    ("maintenance-update", "M1u", "Обслуживание, когда файл новее"),
    ("change", "M2", "Изменить параметры"),
    ("repair", "M3", "Восстановление идёт"),
    ("repaired", "M4", "Восстановлено"),
    ("uninstall", "U1", "Удалить? Данные остаются"),
    ("uninstall-data", "U1·", "Удалить? Поставлена галочка «удалить данные»"),
    ("uninstall-progress", "U2", "Удаление идёт"),
    ("removed", "U3", "Удалено, данные оставлены"),
    ("removed-data", "U3·", "Удалено, данные в корзине"),
    ("e1", "E1", "BoltTorrent не закрывается"),
    ("e2", "E2", "Мало места на диске"),
    ("e3", "E3", "Файл занят"),
    ("e3b", "E3b", "Нет доступа к папке"),
    ("e3c", "E3c", "В папке чужие файлы"),
    ("e4", "E4", "Уже стоит более новая версия"),
    ("e5", "E5", "Файл установки повреждён"),
    ("e6", "E6", "Сбой посередине, всё откатано"),
    ("e7", "E7", "BoltTorrent не установлен"),
    ("e8", "E8", "Работает другая установка"),
];

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

fn installed(s: &mut State, version: &str) {
    s.installed = Some(version.into());
    s.installed_on = Some("20261215".into());
    s.status = Some(Status {
        files: Some(true),
        start_menu: true,
        apps_entry: true,
    });
    s.current = Options::default();
    s.options = s.current;
    s.back = Screen::Maintenance;
    s.origin = Screen::Maintenance;
}

/// A first install's progress at `fraction` of the bar (0.35–0.85 is the copying).
fn copying(s: &mut State, fraction: f32) {
    let total = 113 * MB;
    s.begin(Action::Install);
    s.event(Event::Checking { done: 1, total: 1 });
    s.event(Event::Begin { total: 10 });
    s.event(Event::Step {
        index: 0,
        step: Step::CheckSpace,
    });
    s.event(Event::Step {
        index: 1,
        step: Step::StageFiles,
    });
    let ratio = ((fraction - 0.35) / 0.5).clamp(0., 1.) as f64;
    s.event(Event::Bytes {
        done: (total as f64 * ratio) as u64,
        total,
    });
}

pub fn demo(screen: &str) -> Option<State> {
    let dir = PathBuf::from("C:\\Users\\you\\AppData\\Local\\Programs\\BoltTorrent");
    let data = PathBuf::from("C:\\Users\\you\\AppData\\Roaming\\bolttorrent");
    let mut s = State::blank(dir, data);
    s.ours = Some(OURS.into());
    s.size = 113 * MB;
    s.installed_size = 113 * MB;
    s.free = Some(212 * GB);
    s.data = Some(DataSummary {
        bytes: 1_887_437,
        seeds: Some(37),
    });
    s.opener = Some("qBittorrent".into());
    s.previous = Some("qBittorrent".into());
    s.app = Some(PathBuf::from("bolttorrent.exe"));
    let problem = |s: &mut State, p: Problem, action: Action| {
        s.action = action;
        s.upgrade = s.installed.is_some() && action == Action::Install;
        s.problem = Some(p);
        s.screen = Screen::Problem;
    };
    match screen {
        "welcome" => {}
        "options" => s.screen = Screen::Options,
        "ask" => {
            installed(&mut s, "2.0.0+019c566");
            s.ours = Some("3.0.0+c0ffee1".into());
            s.open = true;
            s.action = Action::Install;
            s.pending = Action::Install;
            s.screen = Screen::Ask;
        }
        "closing" => {
            installed(&mut s, "2.0.0+019c566");
            s.ours = Some("3.0.0+c0ffee1".into());
            s.begin(Action::Install);
            s.event(Event::Begin { total: 12 });
            s.event(Event::Step {
                index: 0,
                step: Step::CloseApp,
            });
        }
        "progress" => copying(&mut s, 0.64),
        "stop" => {
            copying(&mut s, 0.40);
            s.screen = Screen::Stop;
        }
        "done" | "done-assoc" => {
            s.action = Action::Install;
            s.screen = Screen::Done;
            if screen == "done-assoc" {
                s.assoc_kept = Some("qBittorrent".into());
            }
        }
        "updated" => {
            installed(&mut s, "2.0.0+019c566");
            s.ours = Some("3.0.0+c0ffee1".into());
            s.action = Action::Install;
            s.upgrade = true;
            s.relaunched = true;
            s.screen = Screen::Done;
        }
        "maintenance" => {
            installed(&mut s, OURS);
            s.screen = Screen::Maintenance;
        }
        "maintenance-update" => {
            installed(&mut s, "2.0.0+019c566");
            s.ours = Some("3.0.0+c0ffee1".into());
            s.screen = Screen::Maintenance;
        }
        "change" => {
            installed(&mut s, OURS);
            s.options.desktop_shortcut = true;
            s.screen = Screen::Maintenance;
        }
        "repair" => {
            installed(&mut s, OURS);
            s.begin(Action::Repair);
            s.event(Event::Checking { done: 1, total: 1 });
            s.event(Event::Begin { total: 10 });
            s.event(Event::Step {
                index: 2,
                step: Step::StageFiles,
            });
            s.event(Event::Bytes {
                done: 40 * MB,
                total: 100 * MB,
            });
        }
        "repaired" => {
            installed(&mut s, OURS);
            s.action = Action::Repair;
            s.replaced = 1;
            s.fixed = (true, false);
            s.screen = Screen::Done;
        }
        "uninstall" | "uninstall-data" => {
            installed(&mut s, OURS);
            s.delete_data = screen == "uninstall-data";
            s.open = screen == "uninstall";
            s.screen = Screen::Uninstall;
        }
        "uninstall-progress" => {
            installed(&mut s, OURS);
            s.delete_data = true;
            s.open = true;
            s.was_open = true;
            s.screen = Screen::Uninstall;
            s.begin(Action::Uninstall);
            s.event(Event::Begin { total: 8 });
            for (i, step) in [
                Step::CloseApp,
                Step::HandBack,
                Step::RemoveAutostart,
                Step::RemoveNotifications,
                Step::RemoveShortcuts,
            ]
            .into_iter()
            .enumerate()
            {
                s.event(Event::Step { index: i, step });
            }
        }
        "removed" | "removed-data" => {
            s.action = Action::Uninstall;
            s.delete_data = screen == "removed-data";
            s.data_gone = s.delete_data;
            s.screen = Screen::Removed;
        }
        "e1" => {
            installed(&mut s, "2.0.0+019c566");
            s.ours = Some("3.0.0+c0ffee1".into());
            problem(&mut s, Problem::Running, Action::Install);
        }
        "e2" => problem(
            &mut s,
            Problem::Space {
                need: 113 * MB,
                free: 64 * MB,
                drive: Some("C:".into()),
                writing: false,
            },
            Action::Install,
        ),
        "e3" => problem(
            &mut s,
            Problem::Locked {
                file: "bolttorrent.exe".into(),
            },
            Action::Install,
        ),
        "e3b" => problem(
            &mut s,
            Problem::Access {
                path: PathBuf::from("C:\\Program Files\\BoltTorrent"),
            },
            Action::Install,
        ),
        "e4" => {
            installed(&mut s, "3.0.0+c0ffee1");
            let p = Problem::Newer {
                installed: "3.0.0+c0ffee1".into(),
                ours: OURS.into(),
            };
            problem(&mut s, p, Action::Install);
            s.upgrade = false;
        }
        "e5" => problem(&mut s, Problem::Damaged { bare: false }, Action::Install),
        "e6" => {
            let e = SetupError::Shortcut {
                path: PathBuf::from(
                    "C:\\Users\\you\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\BoltTorrent.lnk",
                ),
                source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            };
            let p = Problem::of(&e)?;
            problem(&mut s, p, Action::Install);
        }
        "e7" => problem(&mut s, Problem::NotInstalled, Action::Repair),
        "e3c" => problem(
            &mut s,
            Problem::Foreign {
                path: PathBuf::from("D:\\Sources\\BoltTorrent"),
            },
            Action::Install,
        ),
        "e8" => {
            installed(&mut s, "2.0.0+019c566");
            problem(&mut s, Problem::Busy, Action::Install);
        }
        _ => return None,
    }
    // pictures show the screen as it stands, without its entrance
    s.changed_at = None;
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_screen_has_sample_data() {
        for (name, _, _) in SCREENS {
            let s = demo(name).unwrap_or_else(|| panic!("no demo for {name}"));
            let _ = s.step_name();
        }
        assert!(demo("nonsense").is_none());
        assert_eq!(demo("progress").unwrap().screen, Screen::Progress);
        let p = demo("progress").unwrap().progress.fraction;
        assert!((p - 0.64).abs() < 0.01, "{p}");
    }
}
