//! A document in two views: View > Move/Clone Current Document > Clone to
//! Other View. One of the two tabs has the document, the other an empty
//! stand-in that must never be seen or saved.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::multiwindow::{receive_tab, TabPayload};
use crate::resources::cmd::*;
use egui::{Key, Modifiers};

/// Ctrl, as egui reports it: "command" on every system but macOS.
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

/// The tab beside a clone closes: the clone that is used next has the
/// document, not the empty stand-in.
#[test]
fn a_clone_used_after_closing_a_tab() {
    isolated("clones::a_clone_used_after_closing_a_tab", || {
        let dir = work_dir();
        let files = [dir.join("other.txt"), dir.join("text.txt")];
        for file in &files {
            std::fs::write(file, "apple").unwrap();
        }
        let mut ui = Ui::sized(false, &files, egui::vec2(1400.0, 900.0));
        let ctx = ui.h.ctx.clone();
        ui.app().activate(1);
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        ui.app().activate(0);
        let id = ui.app().tab().id;
        ui.app().remove_tab(id);
        ui.settle();
        let shown = ui.text();
        ui.app().doc().replace_range(0, 0, "x");
        ui.key(CTRL, Key::S);
        let saved = std::fs::read_to_string(&files[1]).unwrap();
        assert_eq!((shown.as_str(), saved.as_str()), ("apple", "xapple"));
    });
}

/// A session is loaded that has the cloned document too: both tabs still
/// go with it.
#[test]
fn a_session_loaded_over_a_clone() {
    isolated("clones::a_session_loaded_over_a_clone", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&path),
            egui::vec2(1400.0, 900.0),
        );
        let ctx = ui.h.ctx.clone();
        let first = ui.app().tab().id;
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        let xml = crate::session::to_npp_xml(ui.app());
        crate::session::load_npp_xml(ui.app(), &xml).unwrap();
        ui.settle();
        let i = ui.app().tabs.iter().position(|t| t.id == first).unwrap();
        ui.app().activate(i);
        ui.settle();
        let shown = ui.text();
        ui.app().doc().replace_range(0, 0, "x");
        ui.key(CTRL, Key::S);
        let saved = std::fs::read_to_string(&path).unwrap();
        assert_eq!((shown.as_str(), saved.as_str()), ("apple", "xapple"));
        assert_eq!(ui.app().tabs.len(), 2);
        ui.app().activate(1 - i);
        assert_eq!(ui.text(), "xapple");
    });
}

/// Read-only and monitoring belong to the document, in whichever view it
/// is, and a monitored document stays read-only.
#[test]
fn read_only_goes_with_the_document() {
    isolated("clones::read_only_goes_with_the_document", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        let mut ui = Ui::sized(false, &[path], egui::vec2(1400.0, 900.0));
        let ctx = ui.h.ctx.clone();
        let state = |ui: &mut Ui| {
            let monitored = ui.app().tabs.iter().filter(|t| t.view.monitoring).count();
            let view = &ui.app().tab().view;
            (view.read_only, view.monitoring, monitored)
        };
        ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        ui.app().run_command(&ctx, IDM_EDIT_TOGGLEREADONLY);
        assert_eq!(state(&mut ui), (true, true, 1), "switched off");
        for _ in 0..2 {
            ui.app().run_command(&ctx, IDM_EDIT_TOGGLESYSTEMREADONLY);
            assert_eq!(state(&mut ui), (true, true, 1), "by the attribute");
        }
        // there and back
        for _ in 0..2 {
            ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
            ui.settle();
            assert_eq!(state(&mut ui), (true, true, 1));
        }
        ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        assert_eq!(state(&mut ui), (false, false, 0));
        ui.app().run_command(&ctx, IDM_EDIT_TOGGLEREADONLY);
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        assert_eq!(state(&mut ui), (true, false, 0));
    });
}

/// What the session and the look-out for changed files know of a cloned
/// document is what its tab in use knows.
#[test]
fn a_clone_in_the_session_and_the_watch() {
    isolated("clones::a_clone_in_the_session_and_the_watch", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&path),
            egui::vec2(1400.0, 900.0),
        );
        let ctx = ui.h.ctx.clone();
        let read_only = |ui: &mut Ui| {
            let xml = crate::session::to_npp_xml(ui.app());
            xml.matches("userReadOnly=\"yes\"").count()
        };
        let id = ui.app().tab().id;
        ui.app().watch.synced(id, path.clone());
        ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        assert_eq!(read_only(&mut ui), 0, "monitored");
        // the file grows, and the document goes back to the first tab
        std::fs::write(&path, "apple pear").unwrap();
        ui.settle();
        assert_eq!(ui.text(), "apple pear");
        let holder = ui.app().tab().id;
        let known = ui.app().watch.stamp(holder);
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        assert_eq!(ui.app().tab().id, id);
        assert!(known.is_some());
        assert_eq!(ui.app().watch.stamp(id), known, "an old stamp");
        // not monitored any more, and read-only set in the clone
        ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        assert_eq!(read_only(&mut ui), 0);
        ui.app().run_command(&ctx, IDM_EDIT_TOGGLEREADONLY);
        assert_eq!(read_only(&mut ui), 2, "set in the clone");
    });
}

/// A tab with unsaved changes comes from another window, and its file is
/// open here in two views: both show what came.
#[test]
fn a_tab_from_another_window_onto_a_clone() {
    isolated("clones::a_tab_from_another_window_onto_a_clone", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&path),
            egui::vec2(1400.0, 900.0),
        );
        let ctx = ui.h.ctx.clone();
        let first = ui.app().tab().id;
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        for used in 0..2 {
            // with the document in the second tab, and in the first
            ui.app().activate(1 - used);
            let mut came = TabPayload::from_tab(ui.app().tab());
            came.text = format!("pear\nplum {used}");
            came.dirty = true;
            ui.app().tab().doc.mark_clean();
            ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
            let before = (ui.text(), ui.app().doc().revision());
            receive_tab(ui.app(), came, None);
            ui.settle();
            // an edit like any other: what is drawn follows, Undo takes it back
            assert!(ui.app().doc().revision() > before.1);
            ui.app().doc().undo();
            assert_eq!((ui.text(), ui.app().doc().is_dirty()), (before.0, false));
            ui.app().doc().redo();
            let shown: Vec<String> = (0..ui.app().tabs.len())
                .map(|i| {
                    ui.app().activate(i);
                    ui.text()
                })
                .collect();
            assert_eq!(shown, vec![format!("pear\nplum {used}"); 2]);
            assert!(ui.app().doc().is_dirty());
            assert!(!ui.app().tab().view.monitoring && !ui.app().tab().view.read_only);
        }
        assert!(ui.app().tabs.iter().any(|t| t.id == first));
    });
}

/// What goes to another window is the document, whichever tab is dragged.
#[test]
fn a_clone_to_another_window() {
    isolated("clones::a_clone_to_another_window", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        let mut ui = Ui::sized(false, &[path], egui::vec2(1400.0, 900.0));
        let ctx = ui.h.ctx.clone();
        ui.app().run_command(&ctx, IDM_VIEW_CLONE_TO_ANOTHER_VIEW);
        for i in 0..2 {
            assert_eq!(TabPayload::of(ui.app(), i).text, "apple", "tab {i}");
        }
    });
}

/// The same file has other changes in each of two windows: a tab that comes
/// from the other one keeps its own, as a document that is not saved yet.
#[test]
fn a_changed_tab_onto_a_changed_document() {
    isolated("clones::a_changed_tab_onto_a_changed_document", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&path),
            egui::vec2(1400.0, 900.0),
        );
        ui.app().doc().replace_range(0, 0, "ours ");
        let mut came = TabPayload::from_tab(ui.app().tab());
        // the same changes: nothing to keep apart
        receive_tab(ui.app(), came.clone(), None);
        assert_eq!(ui.app().tabs.len(), 1);
        came.text = "theirs apple".into();
        receive_tab(ui.app(), came.clone(), None);
        // not changed here, but in another encoding there
        ui.app().activate(0);
        ui.app().doc().mark_clean();
        came.encoding = nex_core::Encoding::Ansi;
        // U+FEFF is text here, not a mark
        came.text = "\u{feff}".into();
        receive_tab(ui.app(), came, None);
        ui.settle();
        let all: Vec<_> = (ui.app().tabs.iter())
            .map(|t| (t.name(), t.doc.text(), t.doc.is_dirty()))
            .collect();
        let tab = |name: &str, text: &str, dirty| (name.to_string(), text.to_string(), dirty);
        let ours = tab("text.txt", "ours apple", false);
        let theirs = tab("text (2).txt", "theirs apple", true);
        assert_eq!(all, [ours, theirs, tab("text (3).txt", "\u{feff}", true)]);
    });
}
