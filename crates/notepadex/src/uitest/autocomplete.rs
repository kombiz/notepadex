//! Edit > Auto-Completion, in the whole program.

use super::driver::Ui;
use super::{isolated, work_dir};
use egui::{Key, Modifiers};

/// Ctrl, as egui reports it: "command" on every system but macOS.
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

/// Edit > Auto-Completion > Function Completion lists the functions of the
/// language, from Notepad++'s files or the user's own.
#[test]
fn function_completion_lists_functions() {
    isolated("autocomplete::function_completion_lists_functions", || {
        let own = crate::app::config_dir().join("autoCompletion");
        std::fs::create_dir_all(&own).unwrap();
        let xml = r#"<NotepadPlus><AutoComplete>
            <KeyWord name="gossamer" func="yes" /></AutoComplete></NotepadPlus>"#;
        std::fs::write(own.join("lua.xml"), xml).unwrap();
        let files = [("a.php", "array_ma"), ("b.lua", "GOSS"), ("c.py", "PRIN")];
        let paths = files.map(|(name, text)| {
            let path = work_dir().join(name);
            std::fs::write(&path, text).unwrap();
            path
        });
        let mut ui = Ui::sized(false, &paths, egui::vec2(1000.0, 700.0));
        let mut lists = |index: usize| {
            ui.app().activate(index);
            ui.settle();
            let end = ui.app().doc().len_chars();
            ui.app().doc().set_caret(end, false);
            ui.settle();
            ui.key(CTRL, Key::Space);
            let list = ui.app().tab().view.lsp.completion.take();
            let entries = list.map(|l| l.entries).unwrap_or_default();
            let named = |e: crate::lsp_ui::CompletionEntry| (e.label, e.kind == Some(3));
            entries.into_iter().map(named).collect::<Vec<_>>()
        };
        assert_eq!(lists(0), [("array_map".to_string(), true)]);
        assert_eq!(lists(1), [("gossamer".to_string(), true)]);
        // Python's file tells upper and lower case apart
        assert_eq!(lists(2), []);
        // Word Completion on input, in a file with a language
        ui.app().doc().replace_range(0, 4, "gossip ");
        ui.app().tab().view.focus = true;
        ui.settle();
        ui.type_text("g");
        let list = ui.app().tab().view.lsp.completion.clone().unwrap();
        assert!(list.entries.iter().any(|e| e.label == "gossip"));
        // the caret leaves the word: so does the list
        ui.key(Modifiers::NONE, Key::Home);
        assert_eq!(ui.app().tab().view.lsp.completion, None);
    });
}
