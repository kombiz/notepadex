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

/// Opens files with these names and texts, with no language server for
/// them, and `api` as the user's own autoCompletion file.
fn open(files: &[(&str, &str)], api: (&str, &str)) -> Ui {
    let settings = crate::app::config_dir();
    std::fs::create_dir_all(settings.join("autoCompletion")).unwrap();
    std::fs::write(
        settings.join("lsp.json"),
        r#"{"enabled": false, "auto_install": false}"#,
    )
    .unwrap();
    let xml = format!(
        "<NotepadPlus><AutoComplete>{}</AutoComplete></NotepadPlus>",
        api.1
    );
    std::fs::write(settings.join("autoCompletion").join(api.0), xml).unwrap();
    let path = |(name, text): &(&str, &str)| {
        let path = work_dir().join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let paths: Vec<_> = files.iter().map(path).collect();
    Ui::sized(false, &paths, egui::vec2(1000.0, 700.0))
}

/// Keys that all arrive in one frame.
fn press_at_once(ui: &mut Ui, keys: &[(Modifiers, Key)]) {
    for &(modifiers, key) in keys {
        ui.h.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }
}

/// Edit > Auto-Completion > Function Completion lists the functions of the
/// language, from Notepad++'s files or the user's own.
#[test]
fn function_completion_lists_functions() {
    isolated("autocomplete::function_completion_lists_functions", || {
        let files = [
            ("a.php", "array_ma"),
            ("b.lua", "GOSS"),
            ("c.py", "PRIN"),
            ("d.cs", "x = Console.WriteL"),
        ];
        let api = r#"<KeyWord name="gossamer" func="yes" />"#;
        let mut ui = open(&files, ("lua.xml", api));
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
        // the name before the point goes with it, and is replaced
        assert_eq!(lists(3), [("Console.WriteLine".to_string(), true)]);
        ui.key(CTRL, Key::Space);
        ui.key(Modifiers::NONE, Key::Tab);
        assert_eq!(ui.text(), "x = Console.WriteLine");

        // the list is of the word before the caret, or gone
        ui.app().activate(0);
        let labels = |ui: &mut Ui| -> Vec<String> {
            let list = ui.app().tab().view.lsp.completion.clone();
            let entries = list.map(|l| l.entries).unwrap_or_default();
            entries.into_iter().map(|e| e.label).collect()
        };
        for (text, key, shown) in [
            ("array_ma + $total", Key::End, 0),
            ("array_ma_custom", Key::End, 0),
            ("array_ma + $total", Key::ArrowLeft, 4),
            ("array_ma + $total", Key::Backspace, 4),
        ] {
            let end = ui.app().doc().len_chars();
            ui.app().doc().replace_range(0, end, text);
            ui.app().doc().set_caret(8, false);
            ui.settle();
            ui.key(CTRL, Key::Space);
            assert_eq!(labels(&mut ui), ["array_map"], "{text} {key:?}");
            // Tab in the same frame takes nothing from the old list
            press_at_once(
                &mut ui,
                &[(Modifiers::NONE, key), (Modifiers::NONE, Key::Tab)],
            );
            ui.settle();
            let is = labels(&mut ui);
            assert!(is.len() == shown, "{text} {key:?}: {is:?}");
            let left = ui.text();
            assert!(!left.contains("array_map"), "{text} {key:?}: {left}");
        }

        // nor from a new one, not seen yet
        let end = ui.app().doc().len_chars();
        let text = "array_ma + array_me";
        ui.app().doc().replace_range(0, end, text);
        ui.app().doc().set_caret(8, false);
        ui.settle();
        ui.key(CTRL, Key::Space);
        let end = (Modifiers::NONE, Key::End);
        press_at_once(
            &mut ui,
            &[end, (Modifiers::NONE, Key::Tab), (CTRL, Key::Space)],
        );
        ui.settle();
        assert_eq!(ui.text(), text);
        assert!(labels(&mut ui).iter().all(|l| l.starts_with("array_me")));
        assert!(!labels(&mut ui).is_empty());

        // a point goes on with a name the language knows, only
        ui.app().activate(3);
        for (text, more) in [("\nConsol", true), ("\nabstra", false)] {
            let end = ui.app().doc().len_chars();
            ui.app().doc().replace_range(end, end, text);
            let end = ui.app().doc().len_chars();
            ui.app().doc().set_caret(end, false);
            ui.app().tab().view.focus = true;
            ui.settle();
            ui.type_text(if more { "e" } else { "c" });
            assert!(!labels(&mut ui).is_empty(), "{text}");
            ui.type_text(".");
            assert_eq!(!labels(&mut ui).is_empty(), more, "{text}");
        }

        // Word Completion on input, in a file with a language
        ui.app().activate(2);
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

/// The list of a document is gone after another one had a list.
#[test]
fn each_document_has_its_own_list() {
    isolated("autocomplete::each_document_has_its_own_list", || {
        let files = [
            ("a.php", "array_mango array_ma"),
            ("b.txt", "alpha alpine al"),
        ];
        let mut ui = open(&files, ("none.xml", ""));
        for (index, key) in [(0, Key::Space), (1, Key::Enter)] {
            ui.app().activate(index);
            ui.settle();
            ui.key(CTRL, Key::End);
            ui.key(CTRL, key);
            assert!(ui.app().tab().view.lsp.completion.is_some(), "{index}");
        }
        ui.app().activate(0);
        ui.settle();
        assert_eq!(ui.app().tab().view.lsp.completion, None);
    });
}

/// Function Parameters Hint: the signatures from Notepad++'s files, with
/// the parameter the caret is in.
#[test]
fn parameters_hint_follows_the_caret() {
    use crate::resources::cmd::*;
    isolated("autocomplete::parameters_hint_follows_the_caret", || {
        let api = r#"<KeyWord name="spin" func="yes">
            <Overload retVal="int"><Param name="int a" /></Overload>
            <Overload retVal="int" descr="Turns.">
              <Param name="int a" /><Param name="int b" /></Overload></KeyWord>
            <KeyWord name="turn" func="yes"><Overload retVal="void" /></KeyWord>"#;
        let mut ui = open(&[("a.c", ""), ("b.c", "")], ("c.xml", api));
        ui.app().activate(0);
        ui.settle();
        // the signature on screen, its parameter in brackets
        let hint = |ui: &mut Ui| {
            let tip = ui.app().tab().view.lsp.calltip.clone()?;
            let mut text: Vec<char> = tip.signatures[tip.current].chars().collect();
            if let Some((a, b)) = tip.param {
                text.insert(b, ']');
                text.insert(a, '[');
            }
            Some(text.into_iter().collect::<String>())
        };
        let type_text = |ui: &mut Ui, text: &str| {
            for c in text.chars() {
                ui.type_text(&c.to_string());
            }
            hint(ui)
        };
        let one = Some("int spin ([int a])".to_string());
        assert_eq!(type_text(&mut ui, "spin("), one);
        let two = Some("int spin (int a, [int b])\nTurns.".to_string());
        assert_eq!(type_text(&mut ui, "\", (\", "), two);
        // a call in the call, and back
        assert_eq!(type_text(&mut ui, "spin("), one);
        assert_eq!(type_text(&mut ui, "1)"), two);
        // in a call nobody knows, the one around it stays
        assert_eq!(type_text(&mut ui, " + helper("), two);
        assert_eq!(type_text(&mut ui, "1, 2, 3)"), two);
        // each document has its own
        ui.app().activate(1);
        ui.settle();
        assert_eq!(
            type_text(&mut ui, "turn("),
            Some("void turn ()".to_string())
        );
        ui.app().activate(0);
        ui.settle();
        assert_eq!(type_text(&mut ui, "2"), two);
        ui.app().activate(1);
        ui.settle();
        assert_eq!(type_text(&mut ui, "3, "), Some("void turn ()".to_string()));
        // two commands in one frame, as a macro plays them
        let ctx = ui.h.ctx.clone();
        ui.app().activate(0);
        ui.app().run_command(&ctx, IDM_EDIT_FUNCCALLTIP_NEXT);
        assert_eq!(hint(&mut ui), Some("int spin (int a)".to_string()));
        ui.app().run_command(&ctx, IDM_EDIT_FUNCCALLTIP_PREVIOUS);
        assert_eq!(hint(&mut ui), two);
        // another language has other functions
        let id = ui.app().tab().id;
        let text = nex_core::lang::normal_text();
        ui.app().lsp.chosen.insert(id, text);
        ui.settle();
        assert_eq!(hint(&mut ui), None);
        ui.app().lsp.chosen.remove(&id);
        ui.app().run_command(&ctx, IDM_EDIT_FUNCCALLTIP);
        ui.settle();
        assert_eq!(hint(&mut ui), two);
        ui.app().activate(0);
        ui.settle();
        for key in [Key::Home, Key::End] {
            ui.key(Modifiers::NONE, key);
        }
        assert_eq!(type_text(&mut ui, ")"), None);
        // a language server's hint is the server's to change
        let of_server = crate::lsp_ui::CallTip {
            signatures: vec!["served".into()],
            ..Default::default()
        };
        ui.app().tab().view.lsp.calltip = Some(of_server);
        assert_eq!(type_text(&mut ui, "spin("), Some("served".to_string()));
    });
}
