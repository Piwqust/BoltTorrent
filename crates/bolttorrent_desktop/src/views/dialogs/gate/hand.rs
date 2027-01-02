//! The press on «Скачать», once the files are known (issue #113). The engine answers when it has looked at the
//! disk. One that answers at once settles everything while the dialog still stands: it goes with the torrent in
//! the list, or stays and says what is wrong. After `QUICK` it goes without the answer: the torrent is in the
//! list as one that is being added (`model/under_way.rs`), and what goes wrong later is told in a note that
//! brings the dialog back with everything that was chosen in it.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{AsyncApp, Context, Entity, WeakEntity};

use super::{
    GateView,
    here::show_action,
    kept::{Kept, KeptOne},
    one::Id,
};
use crate::{
    api::{AddRequest, Kind, Preview, Source},
    i18n::{L, Lf},
    model::{AppModel, QUICK, ToastAction, ToastTone},
    present::{after_colon, engine_text},
    views::{
        dialogs::{links, quick},
        have,
    },
};

/// One torrent of the press.
pub(super) struct Order {
    pub id: Id,
    pub req: AddRequest,
    pub preview: Rc<Preview>,
    /// It is in the list: only its trackers go there.
    pub merges: bool,
}

/// One press, while the engine is asked for its torrents one after another.
struct Press {
    model: Entity<AppModel>,
    gate: WeakEntity<GateView>,
    gate_gen: u64,
    apart: bool,
    kind: Kind,
    /// The dialog had one torrent, not a list.
    alone: bool,
    /// The folder to remember once a torrent is in.
    keep: Option<String>,
    /// All that leaves the dialog with it.
    all: Vec<Source>,
    /// Some of it comes into the list.
    brings: bool,
    kept: Kept,
    /// The dialog waits no more.
    gone: Cell<bool>,
    over: Cell<bool>,
    /// Refused while the dialog stood: these stay in it.
    stay: RefCell<Vec<Source>>,
    /// The first that came in.
    first: RefCell<Option<String>>,
    /// The tab and the row picked in it when the dialog went.
    was_picked: RefCell<Option<(Kind, Option<String>)>>,
    /// Refused later, each with its name and the reason; the note about them has the way back.
    failed: Rc<RefCell<Vec<(String, String, KeptOne)>>>,
    note: Cell<Option<u64>>,
}

impl GateView {
    /// Asks the engine for `orders`, in their order. `all`: what leaves the dialog with this press.
    pub(super) fn hand_over(&mut self, orders: Vec<Order>, all: Vec<Source>, cx: &mut Context<Self>) {
        if orders.is_empty() {
            return self.model.update(cx, |m, cx| m.leave_gate(&all, cx));
        }
        self.busy = true;
        cx.notify();
        let press = Rc::new(Press {
            model: self.model.clone(),
            gate: cx.weak_entity(),
            gate_gen: self.gate_gen,
            apart: self.apart,
            kind: self.kind,
            alone: !self.is_list(),
            keep: (self.kind == Kind::Intake && self.keeps_folder(cx)).then(|| self.folder.clone()),
            all,
            brings: orders.iter().any(|o| !o.merges),
            kept: self.kept(self.ones().filter(|one| orders.iter().any(|o| o.id == one.id))),
            gone: Cell::new(false),
            over: Cell::new(false),
            stay: RefCell::default(),
            first: RefCell::default(),
            was_picked: RefCell::default(),
            failed: Rc::default(),
            note: Cell::new(None),
        });
        let ways = self.model.update(cx, |m, cx| {
            m.adds_begin(orders.iter().map(|o| (!o.merges).then_some((&o.req, &*o.preview))), cx)
        });
        let waits = press.clone();
        cx.spawn(async move |_: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(QUICK).await;
            if !waits.over.get() {
                waits.let_go(cx);
            }
        })
        .detach();
        let torrents = self.model.read(cx).backend().torrents();
        cx.spawn(async move |_: WeakEntity<Self>, cx: &mut AsyncApp| {
            for (order, way) in orders.into_iter().zip(ways) {
                let Order { id, req, preview, merges } = order;
                let source = req.source.clone();
                if let Some(way) = way {
                    press.model.update(cx, |m, cx| m.add_in_turn(way, cx));
                }
                let answer = torrents.add(req).await;
                if let Some(way) = way {
                    let hash = answer.as_deref().ok();
                    press.model.update(cx, |m, cx| m.add_ends(way, hash, cx));
                }
                match answer {
                    Ok(hash) => press.model.update(cx, |m, cx| press.added(&source, hash, &preview, merges, m, cx)),
                    Err(e) => press.refused(id, source, &preview, &e, cx),
                }
            }
            press.over.set(true);
            press.let_go(cx);
            press.model.update(cx, |m, cx| press.tell_all(m, cx));
        })
        .detach();
    }
}

impl Press {
    /// The dialog this was pressed in, if it is still open and waits.
    fn in_dialog<R>(
        &self,
        cx: &mut AsyncApp,
        f: impl FnOnce(&mut GateView, &mut Context<GateView>) -> R,
    ) -> Option<R> {
        if self.gone.get() {
            return None;
        }
        self.gate.update(cx, |gate, cx| (gate.gate_gen == self.gate_gen).then(|| f(gate, cx))).ok()?
    }

    /// The dialog waits no more: what it was about leaves it, but for what was refused.
    fn let_go(&self, cx: &mut AsyncApp) {
        let same = self.in_dialog(cx, |gate, cx| {
            gate.busy = false;
            cx.notify();
        });
        if self.gone.replace(true) || same.is_none() {
            return;
        }
        self.model.update(cx, |m, cx| {
            let stay = self.stay.borrow();
            let leaves: Vec<Source> = self.all.iter().filter(|s| !stay.contains(s)).cloned().collect();
            m.leave_gate(&leaves, cx);
            let first = self.first.borrow().clone();
            // All of them refused: the dialog stays, and so does what is under it.
            if !self.brings || self.over.get() && first.is_none() {
                return;
            }
            m.set_mode(self.kind, cx);
            match first {
                Some(hash) => m.select(Some(hash), cx),
                None => *self.was_picked.borrow_mut() = Some(picked(m)),
            }
        });
    }

    fn added(
        &self,
        source: &Source,
        hash: String,
        p: &Preview,
        merges: bool,
        m: &mut AppModel,
        cx: &mut Context<AppModel>,
    ) {
        have::added(m, source, &hash);
        let unseen = self.apart && !m.shown;
        if merges {
            if !unseen {
                m.toast(quick::merged_text(&p.name), ToastTone::Ok, None, Some(show_action(hash)), cx);
            }
            return;
        }
        if let Some(folder) = &self.keep {
            m.remember_add_folder(folder, cx);
        }
        if self.first.borrow().is_none() {
            *self.first.borrow_mut() = Some(hash.clone());
            // Nobody has picked another one while the disk was waited for.
            if self.was_picked.take().is_some_and(|was| was == picked(m)) {
                m.select(Some(hash.clone()), cx);
            }
        }
        if unseen {
            return;
        }
        let show = self.alone.then(|| have::show_action(m, &hash)).flatten();
        if self.kind == Kind::Air {
            let text = Lf!(
                "“{name}” — checking the files, then seeding through the VPN",
                "«{name}» — проверяем файлы и раздаём через VPN",
                name = p.name,
            );
            m.toast(text, ToastTone::Ok, None, show, cx);
        } else {
            let words = crate::model_toasts::added_words;
            m.toast_joined("added", p.name.clone(), ToastTone::Ok, None, show, words, cx);
        }
    }

    fn refused(&self, id: Id, source: Source, p: &Preview, e: &anyhow::Error, cx: &mut AsyncApp) {
        let why = after_colon(&engine_text(&format!("{e:#}")));
        let said = self.in_dialog(cx, |gate, cx| {
            if self.alone {
                return gate.say_trouble(L("Couldn't add the torrent", "Не удалось добавить"), e, cx);
            }
            if let Some(one) = gate.one_mut(id) {
                one.refused = Some(why.clone());
                one.on = false;
            }
            cx.notify();
        });
        if said.is_some() {
            return self.stay.borrow_mut().push(source);
        }
        let Some(mut one) = self.kept.ones.iter().find(|k| k.source == source).cloned() else { return };
        one.refused = Some(why.clone());
        let name = if p.name.is_empty() { links::name_of(&source) } else { p.name.clone() };
        self.failed.borrow_mut().push((name, why, one));
        self.model.update(cx, |m, cx| {
            if self.failed.borrow().len() == 1 {
                m.tell_unseen(&self.failed_words(), self.apart, cx);
            }
            self.note_failed(m, cx);
        });
    }

    fn failed_words(&self) -> String {
        let failed = self.failed.borrow();
        links::failed_words(failed.iter().map(|(name, why, _)| (name.as_str(), why.as_str())))
    }

    /// One note for all of a press, which grows with them: as many as a list of torrents may have would
    /// push each other out, and with them the way back.
    fn note_failed(&self, m: &mut AppModel, cx: &mut Context<AppModel>) {
        if let Some(id) = self.note.take() {
            m.dismiss(id, cx);
        }
        let (failed, kind) = (self.failed.clone(), self.kind);
        let kept = self.kept.with(Vec::new());
        let again = ToastAction::new(L("Retry", "Повторить"), move |m, cx| {
            let ones: Vec<KeptOne> = failed.take().into_iter().map(|(_, _, one)| one).collect();
            let sources: Vec<Source> = ones.iter().map(|one| one.source.clone()).collect();
            if !sources.is_empty() {
                m.adding.again = Some(kept.with(ones));
                m.ask_here(kind, sources, cx);
            }
        });
        let id = m.toast(self.failed_words(), ToastTone::Error, None, Some(again), cx);
        self.note.set(Some(id));
    }

    /// The end of the line: of several refused only the first was told outside the window.
    fn tell_all(&self, m: &mut AppModel, cx: &mut Context<AppModel>) {
        if self.failed.borrow().len() > 1 {
            m.tell_unseen(&self.failed_words(), self.apart, cx);
        }
    }
}

/// The open tab and the row picked in it.
fn picked(m: &AppModel) -> (Kind, Option<String>) {
    (m.mode, m.list.selected.get(m.mode).clone())
}
