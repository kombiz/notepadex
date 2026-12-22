//! Find in Files and Replace in Files, from the Find dialog.

use super::driver::Ui;
use super::{isolated, work_dir};
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use nex_core::Encoding;

/// Ctrl+Shift, as egui reports it: "command" on every system but macOS.
const CTRL_SHIFT: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    shift: true,
    ..Modifiers::NONE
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
