//! Find in Files and Replace in Files, from the Find dialog.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::find_ops::{show_results_editable, FileHits, Hit};
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use nex_core::Encoding;

/// Ctrl, as egui reports it: "command" on every system but macOS.
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};
const CTRL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..CTRL
};

fn click(ui: &mut Ui, label: &str) {
    let at = ui
        .seen()
        .into_iter()
        .find(|s| s.role == Role::Button && s.label == label)
        .unwrap_or_else(|| panic!("no button {label}"))
        .rect;
    ui.click_at(at.center());
}

/// UTF-16 files are found and changed, and keep their encoding. Binary
/// files, and UTF-16 that would not survive being saved, stay as they are.
#[test]
fn utf16_files() {
    isolated("search::utf16_files", || {
        let dir = work_dir();
        let text = |word: &str| format!("first line\r\n{word} naïve 日本 😀\r\n");
        let encodings = [
            ("utf8.txt", Encoding::Utf8),
            ("utf16le.txt", Encoding::Utf16LeBom),
            ("utf16be.txt", Encoding::Utf16BeBom),
        ];
        for (name, encoding) in encodings {
            std::fs::write(dir.join(name), nex_core::encode(&text("apple"), encoding)).unwrap();
        }
        let binary = b"\x7fELF\0\0apple\0".to_vec();
        std::fs::write(dir.join("binary.bin"), &binary).unwrap();
        // half a character at the end
        let mut broken = nex_core::encode("apple", Encoding::Utf16LeBom);
        broken.push(b'x');
        std::fs::write(dir.join("broken.txt"), &broken).unwrap();

        let mut ui = Ui::sized(false, &[], egui::vec2(1400.0, 900.0));
        ui.key(CTRL_SHIFT, Key::F);
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "apple");
        find.set_text("IDREPLACEWITH", "pear");
        find.set_text("IDD_FINDINFILES_DIR_COMBO", dir.display().to_string());
        ui.settle();

        click(&mut ui, "Find All");
        // the search runs on a thread of its own
        let started = std::time::Instant::now();
        let found = loop {
            ui.settle();
            match ui.message() {
                Some(m) if m.starts_with("Search ") => break m,
                _ => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
            assert!(started.elapsed().as_secs() < 30, "the search did not end");
        };
        assert!(found.contains("4 hits in 4 files of 5 searched"), "{found}");

        ui.key(CTRL_SHIFT, Key::F);
        click(&mut ui, "Replace in Files");
        click(&mut ui, "Yes");
        let done = ui.message().unwrap_or_default();
        assert!(
            done.contains("3 occurrences were replaced in 3 files; not saved: "),
            "{done}"
        );
        assert!(done.ends_with("broken.txt"), "{done}");
        for (name, encoding) in encodings {
            assert_eq!(
                std::fs::read(dir.join(name)).unwrap(),
                nex_core::encode(&text("pear"), encoding),
                "{name}"
            );
        }
        assert_eq!(std::fs::read(dir.join("binary.bin")).unwrap(), binary);
        assert_eq!(std::fs::read(dir.join("broken.txt")).unwrap(), broken);
    });
}

/// "Edit search results" does not save a broken UTF-16 file without the
/// bytes it could not show.
#[test]
fn broken_utf16_in_editable_results() {
    isolated("search::broken_utf16_in_editable_results", || {
        let path = work_dir().join("broken.txt");
        let mut broken = nex_core::encode("apple", Encoding::Utf16LeBom);
        broken.push(b'x');
        std::fs::write(&path, &broken).unwrap();

        // closed, and open in a tab
        for open in [vec![], vec![path.clone()]] {
            let mut ui = Ui::sized(false, &open, egui::vec2(1400.0, 900.0));
            let hit = Hit {
                line: 0,
                cols: (0, 5),
                text: "apple".into(),
                more: Vec::new(),
            };
            let file = FileHits {
                name: "broken.txt".into(),
                path: Some(path.clone()),
                tab: None,
                hits: vec![hit],
                collapsed: false,
                notes: Vec::new(),
            };
            show_results_editable(ui.app(), "Results".into(), vec![file]);
            ui.settle();
            let excerpt = ui
                .seen()
                .into_iter()
                .filter(|s| s.value.starts_with("apple"))
                // under the editor, which shows the file too when it is open
                .max_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
                .expect("no excerpt");
            ui.click_at(excerpt.rect.left_center() + egui::vec2(2.0, 0.0));
            ui.type_text("pine");
            ui.key(CTRL, Key::S);
            let done = ui.message().unwrap_or_default();
            assert!(done.contains("Saved 0 files; not saved"), "{done}");
            assert_eq!(std::fs::read(&path).unwrap(), broken);
        }
    });
}

/// Replace leaves read-only documents alone, one match at a time and in
/// Replace in Files.
#[test]
fn replace_and_read_only() {
    isolated("search::replace_and_read_only", || {
        let dir = work_dir();
        let path = dir.join("locked.txt");
        std::fs::write(&path, "apple apple").unwrap();
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&path),
            egui::vec2(1400.0, 900.0),
        );
        ui.app().tab().view.read_only = true;
        ui.key(CTRL, Key::H);
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "apple");
        find.set_text("IDREPLACEWITH", "pear");
        ui.app().doc().select(0, 5);
        ui.settle();
        click(&mut ui, "Replace");
        assert_eq!(ui.text(), "apple apple");
        let done = ui.message().unwrap_or_default();
        assert!(done.contains("read only"), "{done}");

        // the folder of the open document and the one searched, each named
        // straight and by a detour (as Save As and sessions leave it)
        let detour = dir.join("..").join("work");
        for (open, folder) in [
            (&dir, &dir),
            (&dir, &detour),
            (&detour, &dir),
            (&detour, &detour),
        ] {
            ui.app().doc().path = Some(open.join("locked.txt"));
            let find = &mut ui.app().dialogs.find;
            find.set_text("IDD_FINDINFILES_DIR_COMBO", folder.display().to_string());
            ui.key(CTRL_SHIFT, Key::F);
            click(&mut ui, "Replace in Files");
            click(&mut ui, "Yes");
            let done = ui.message().unwrap_or_default();
            assert!(done.contains("in 0 files; read only: "), "{done}");
            assert_eq!(ui.text(), "apple apple");
            assert_eq!(std::fs::read(&path).unwrap(), b"apple apple");
        }
    });
}

/// The box beside "Replace All in All Opened Documents" asks first, and is
/// ticked at the start.
#[test]
fn replace_in_opened_documents_asks() {
    isolated("search::replace_in_opened_documents_asks", || {
        let path = work_dir().join("text.txt");
        std::fs::write(&path, "apple apple").unwrap();
        let mut ui = Ui::sized(false, &[path], egui::vec2(1400.0, 900.0));
        ui.key(CTRL, Key::H);
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "apple");
        find.set_text("IDREPLACEWITH", "pear");
        ui.settle();
        let all = |ui: &mut Ui| {
            let button = ui
                .seen()
                .into_iter()
                .find(|s| s.role == Role::Button && s.label.starts_with("Replace All in"))
                .expect("no Replace All in All Opened Documents");
            ui.click_at(button.rect.center());
        };
        all(&mut ui);
        assert_eq!(ui.text(), "apple apple", "it did not ask");
        click(&mut ui, "No");
        assert_eq!(ui.text(), "apple apple");
        all(&mut ui);
        click(&mut ui, "Yes");
        assert_eq!(ui.text(), "pear pear");

        ui.app().doc().undo();
        let find = &mut ui.app().dialogs.find;
        find.set_checked("IDC_CONFIRMREPLACEOPENDOCS", false);
        all(&mut ui);
        assert_eq!(ui.text(), "pear pear", "it asked");

        // nothing to find: nothing between all the characters either
        ui.app().dialogs.find.set_text("IDFINDWHAT", "");
        all(&mut ui);
        assert_eq!(ui.text(), "pear pear");
    });
}

/// A file open in two tabs by two names of its folder: the one named as
/// the file that was found counts.
#[test]
fn replace_takes_the_tab_named_so() {
    isolated("search::replace_takes_the_tab_named_so", || {
        let dir = work_dir();
        let path = dir.join("text.txt");
        std::fs::write(&path, "apple").unwrap();
        std::fs::write(dir.join("other.txt"), "apple").unwrap();
        let files = [dir.join("other.txt"), path.clone()];
        let mut ui = Ui::sized(false, &files, egui::vec2(1400.0, 900.0));
        let detour = dir.join("..").join("work").join("text.txt");
        ui.app().tabs[0].doc.path = Some(detour);
        ui.app().tabs[1].view.read_only = true;
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "apple");
        find.set_text("IDREPLACEWITH", "pear");
        find.set_text("IDD_FINDINFILES_DIR_COMBO", dir.display().to_string());
        find.set_text("IDD_FINDINFILES_FILTERS_COMBO", "text.txt");
        ui.key(CTRL_SHIFT, Key::F);
        click(&mut ui, "Replace in Files");
        click(&mut ui, "Yes");
        let done = ui.message().unwrap_or_default();
        assert!(done.contains("in 0 files; read only: "), "{done}");
        assert_eq!(ui.app().tabs[0].doc.text(), "apple");
    });
}

/// A regular expression that is not valid is not "0 occurrences".
#[test]
fn replace_with_a_broken_expression() {
    isolated("search::replace_with_a_broken_expression", || {
        let dir = work_dir();
        std::fs::write(dir.join("text.txt"), "apple").unwrap();
        let mut ui = Ui::sized(false, &[], egui::vec2(1400.0, 900.0));
        ui.key(CTRL_SHIFT, Key::F);
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "(");
        find.set_text("IDREPLACEWITH", "pear");
        find.set_text("IDD_FINDINFILES_DIR_COMBO", dir.display().to_string());
        find.set_text("radio:IDNORMAL", "IDREGEXP");
        ui.settle();
        click(&mut ui, "Replace in Files");
        click(&mut ui, "Yes");
        let done = ui.message().unwrap_or_default();
        assert!(done.contains("Invalid Regular Expression"), "{done}");
        ui.key(CTRL, Key::H);
        ui.app()
            .dialogs
            .find
            .set_checked("IDC_CONFIRMREPLACEOPENDOCS", false);
        click(&mut ui, "Replace All in All Opened Documents");
        let done = ui.message().unwrap_or_default();
        assert!(done.contains("Invalid Regular Expression"), "{done}");
    });
}

/// Read-only and monitoring belong to the document, in whichever view it
/// is, and a monitored document stays read-only.
#[test]
fn read_only_goes_with_the_document() {
    use crate::resources::cmd::*;
    isolated("search::read_only_goes_with_the_document", || {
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

/// The tab beside a clone closes: the clone that is used next has the
/// document, not the empty stand-in.
#[test]
fn a_clone_used_after_closing_a_tab() {
    use crate::resources::cmd::*;
    isolated("search::a_clone_used_after_closing_a_tab", || {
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

/// What the session and the look-out for changed files know of a cloned
/// document is what its tab in use knows.
#[test]
fn a_clone_in_the_session_and_the_watch() {
    use crate::resources::cmd::*;
    isolated("search::a_clone_in_the_session_and_the_watch", || {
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

/// A session is loaded that has the cloned document too: both tabs still
/// go with it.
#[test]
fn a_session_loaded_over_a_clone() {
    use crate::resources::cmd::*;
    isolated("search::a_session_loaded_over_a_clone", || {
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
