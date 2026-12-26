//! Replace in open documents, from the Find dialog: all of them at once, and
//! those that Replace in Files finds under another name.

use super::driver::Ui;
use super::{isolated, work_dir};
use egui::accesskit::Role;
use egui::{Key, Modifiers};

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
        // (the last one: the toolbar has a Replace too)
        .rfind(|s| s.role == Role::Button && s.label == label)
        .unwrap_or_else(|| panic!("no button {label}"))
        .rect;
    ui.click_at(at.center());
}

/// Presses Replace in Files and waits for its window to list the changes.
fn list_changes(ui: &mut Ui) {
    click(ui, "Replace in Files");
    let started = std::time::Instant::now();
    while !shows(ui, "searched)") {
        assert!(started.elapsed().as_secs() < 30, "the search did not end");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn shows(ui: &mut Ui, text: &str) -> bool {
    ui.settle();
    let seen = ui.seen();
    seen.iter()
        .any(|s| s.label.contains(text) || s.value.contains(text))
}

/// Replace in Files.
#[test]
fn replace_and_read_only() {
    isolated("replace_open::replace_and_read_only", || {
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
            list_changes(&mut ui);
            assert!(shows(&mut ui, "Left out (1)"), "{open:?} {folder:?}");
            assert!(shows(&mut ui, "0 matches in 0 files"));
            click(&mut ui, "Close");
            assert_eq!(ui.text(), "apple apple");
            assert_eq!(std::fs::read(&path).unwrap(), b"apple apple");
        }
    });
}

/// ticked at the start.
#[test]
fn replace_in_opened_documents_asks() {
    isolated("replace_open::replace_in_opened_documents_asks", || {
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

/// the file that was found counts.
#[test]
fn replace_takes_the_tab_named_so() {
    isolated("replace_open::replace_takes_the_tab_named_so", || {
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
        list_changes(&mut ui);
        assert!(shows(&mut ui, "Left out (1)"));
        assert_eq!(ui.app().tabs[0].doc.text(), "apple");
    });
}

/// is of the tab that is changed.
#[test]
fn replace_lists_the_tab_it_changes() {
    isolated("replace_open::replace_lists_the_tab_it_changes", || {
        let dir = work_dir();
        let files = ["text.txt", "other.txt"].map(|name| dir.join(name));
        for file in &files {
            std::fs::write(file, "apple").unwrap();
        }
        let mut ui = Ui::sized(false, &files, egui::vec2(1400.0, 900.0));
        let detour = dir.join("..").join("work");
        let longer = detour.join("..").join("work");
        for (i, (folder, text)) in [(&detour, " one"), (&longer, " two")].iter().enumerate() {
            let doc = &mut ui.app().tabs[i].doc;
            doc.path = Some(folder.join("text.txt"));
            doc.replace_range(5, 5, text);
        }
        // (it takes the word at the caret)
        ui.key(CTRL_SHIFT, Key::F);
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "apple");
        find.set_text("IDREPLACEWITH", "pear");
        find.set_text("IDD_FINDINFILES_DIR_COMBO", dir.display().to_string());
        find.set_text("IDD_FINDINFILES_FILTERS_COMBO", "text.txt");
        list_changes(&mut ui);
        click(&mut ui, "Replace 1 match in 1 file");
        assert!(shows(&mut ui, "Replaced 1 match in 1 file"));
        let texts = ui.app().tabs.iter().map(|t| t.doc.text());
        assert_eq!(texts.collect::<Vec<_>>(), ["pear one", "apple two"]);
    });
}

/// A file open by the name of a link to it: its unsaved text counts.
#[cfg(unix)]
#[test]
fn replace_in_a_file_open_by_a_link() {
    isolated("replace_open::replace_in_a_file_open_by_a_link", || {
        let dir = work_dir();
        std::fs::write(dir.join("target.txt"), "hello").unwrap();
        let link = dir.join("link.txt");
        std::os::unix::fs::symlink(dir.join("target.txt"), &link).unwrap();
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&link),
            egui::vec2(1400.0, 900.0),
        );
        ui.app().doc().path = Some(link);
        ui.app().doc().replace_range(0, 5, "apple");
        ui.key(CTRL_SHIFT, Key::F);
        let find = &mut ui.app().dialogs.find;
        find.set_text("IDFINDWHAT", "apple");
        find.set_text("IDREPLACEWITH", "pear");
        find.set_text("IDD_FINDINFILES_DIR_COMBO", dir.display().to_string());
        find.set_text("IDD_FINDINFILES_FILTERS_COMBO", "link.txt");
        list_changes(&mut ui);
        click(&mut ui, "Replace 1 match in 1 file");
        assert_eq!(ui.text(), "pear");
    });
}

/// A regular expression that is not valid is not "0 occurrences".
#[test]
fn replace_with_a_broken_expression() {
    isolated("replace_open::replace_with_a_broken_expression", || {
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

/// Undo finds the tab too when the file was opened again by its other name.
#[cfg(unix)]
#[test]
fn undo_in_a_file_opened_by_its_other_name() {
    isolated(
        "replace_open::undo_in_a_file_opened_by_its_other_name",
        || {
            let dir = nex_core::fs::canonicalize(&work_dir()).unwrap();
            let target = dir.join("target.txt");
            std::fs::write(&target, "apple").unwrap();
            let link = dir.join("link.txt");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            let mut ui = Ui::sized(
                false,
                std::slice::from_ref(&link),
                egui::vec2(1400.0, 900.0),
            );
            ui.app().doc().path = Some(link);
            ui.key(CTRL_SHIFT, Key::F);
            let find = &mut ui.app().dialogs.find;
            find.set_text("IDFINDWHAT", "apple");
            find.set_text("IDREPLACEWITH", "pear");
            find.set_text("IDD_FINDINFILES_DIR_COMBO", dir.display().to_string());
            find.set_text("IDD_FINDINFILES_FILTERS_COMBO", "target.txt");
            list_changes(&mut ui);
            click(&mut ui, "Replace 1 match in 1 file");
            assert_eq!(ui.text(), "pear");
            // saved, closed and opened again
            std::fs::write(&target, "pear").unwrap();
            let mut again = nex_core::Document::load(&target).unwrap();
            again.path = Some(target.clone());
            let tab = ui.app().tab();
            tab.doc = again;
            click(&mut ui, "Undo");
            assert!(shows(&mut ui, "Undid the replacement"));
            assert_eq!(ui.text(), "apple");
            assert_eq!(std::fs::read(&target).unwrap(), b"pear", "left to the tab");
        },
    );
}
