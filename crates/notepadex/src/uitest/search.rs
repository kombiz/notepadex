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
        list_changes(&mut ui);
        assert!(shows(&mut ui, "Left out (1)"), "broken.txt");
        click(&mut ui, "Replace 3 matches in 3 files");
        let started = std::time::Instant::now();
        while !shows(&mut ui, "Replaced 3 matches in 3 files") {
            assert!(started.elapsed().as_secs() < 30, "it did not end");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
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
            list_changes(&mut ui);
            assert!(shows(&mut ui, "Left out (1)"), "{open:?} {folder:?}");
            assert!(shows(&mut ui, "0 matches in 0 files"));
            click(&mut ui, "Close");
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
        list_changes(&mut ui);
        assert!(shows(&mut ui, "Left out (1)"));
        assert_eq!(ui.app().tabs[0].doc.text(), "apple");
    });
}

/// A file open in two tabs, neither by its own name: what the window lists
/// is of the tab that is changed.
#[test]
fn replace_lists_the_tab_it_changes() {
    isolated("search::replace_lists_the_tab_it_changes", || {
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
    isolated("search::replace_in_a_file_open_by_a_link", || {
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
