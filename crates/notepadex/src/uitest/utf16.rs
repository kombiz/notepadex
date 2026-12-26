//! UTF-16 files in Find in Files, Replace in Files and the editable results.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::find_ops::show_results_editable;
use crate::hits::{FileHits, Hit};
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

/// files, and UTF-16 that would not survive being saved, stay as they are.
#[test]
fn utf16_files() {
    isolated("utf16::utf16_files", || {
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

/// bytes it could not show.
#[test]
fn broken_utf16_in_editable_results() {
    isolated("utf16::broken_utf16_in_editable_results", || {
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
                hits: vec![hit].into(),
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
