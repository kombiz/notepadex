//! View > Markdown Preview.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::panels::Panel;
use egui::vec2;

const TEXT: &str = "# Fixes in my fork that may be useful to you and to others

Take any of these you like, or none. The list was checked against your `develop`
of 24 December by reading the code, so these should still be **open** there.

## Text or changes can be lost

- **Reload from Disk (Ctrl+R)** replaces a document with unsaved changes without asking. Mine asks first. (https://example.com/pull/12)
- **Monitoring** can be started on a `document` with unsaved changes, and the next change of the file replaces them. See [the change](https://example.com/pull/18).
    - One inside another, long enough to need a second line in a panel of this width, as they often do.
- Short.

### Smaller

1. First of a list with numbers, which goes on for more than one line in a panel of this width.
2. Second.

> A quotation that is long enough for two lines, so that the space between them can be seen.

```rust
fn main() {}
```

| Name | Value |
|---|---|
| one | 1 |

The end.
";

/// `text` in a new file, or in a document without one, and its preview.
fn open(dark: bool, name: Option<&str>, text: &str) -> Ui {
    let files: Vec<_> = name.iter().map(|n| work_dir().join(n)).collect();
    for f in &files {
        std::fs::write(f, text).unwrap();
    }
    let mut ui = Ui::sized(dark, &files, vec2(1300.0, 1000.0));
    if files.is_empty() {
        ui.app().doc().insert(text);
    }
    ui.app().panels.toggle(Panel::MarkdownPreview);
    ui.settle();
    ui
}

/// The preview, once its font is there (it is looked up once in a process).
fn drawn(dark: bool) {
    let mut ui = open(dark, Some("fixes.md"), TEXT);
    for _ in 0..100 {
        ui.frame();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    ui.shot("preview");
    // an address in the text is a link, without what is around it
    let links = ui.seen().into_iter().filter(|s| s.role == egui::Role::Link);
    let links: Vec<_> = links.map(|s| s.label).collect();
    assert_eq!(links, ["https://example.com/pull/12", "the change"]);
}

#[test]
fn light() {
    isolated("preview::light", || drawn(false));
}

#[test]
fn dark() {
    isolated("preview::dark", || drawn(true));
}

/// Text selected in the preview is what Ctrl+C copies, not the line of the
/// caret in the editor.
#[test]
fn selected_text_is_copied() {
    isolated("preview::selected_text_is_copied", || {
        let mut ui = open(
            false,
            Some("a.md"),
            "# Title\n\nSome **strong** words.\n\n- One\n- Two\n",
        );
        ui.app().tab().view.focus = true;
        ui.settle();
        let place = |ui: &Ui, label: &str| {
            let all = ui.seen().into_iter();
            let mut found = all.filter(|s| {
                [&s.label, &s.value].contains(&&label.to_string()) && s.rect.left() > 700.0
            });
            found.next().unwrap_or_else(|| panic!("no {label}")).rect
        };
        let (from, to) = (place(&ui, "Title"), place(&ui, "One"));
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        ui.hover(from.left_center());
        ui.h.event(button(from.left_center(), true));
        ui.frame();
        let end = to.right_center();
        for part in [0.3, 0.6, 1.0] {
            ui.h.event(egui::Event::PointerMoved(
                from.left_center().lerp(end, part),
            ));
            ui.frame();
        }
        ui.h.event(button(end, false));
        ui.settle();
        ui.shot("selected");
        ui.h.event(egui::Event::Copy);
        ui.settle();
        assert_eq!(ui.clipboard, "Title\nSome strong words.\nOne");
    });
}

/// A document that was not saved yet, and a file that is no Markdown.
#[test]
fn any_text_is_shown() {
    isolated("preview::any_text_is_shown", || {
        for name in [None, Some("notes.txt")] {
            let mut ui = open(false, name, "# Title\n\nSome words.\n");
            let title = |s: &super::driver::Seen| s.value == "Title" || s.label == "Title";
            assert!(ui.seen().iter().any(title), "{name:?}");
            // all of it is copied; as text it is the Markdown
            let mut all = ui.seen().into_iter();
            // (the toolbar has one too)
            let copy = all.rfind(|s| s.label == "Copy");
            ui.click_at(copy.unwrap().rect.center());
            assert_eq!(ui.clipboard, "# Title\n\nSome words.\n", "{name:?}");
        }
    });
}

/// Right click > Convert to Markdown: a web page's text, and plain text.
#[test]
fn text_is_converted() {
    isolated("preview::text_is_converted", || {
        let page =
            "<h1>Title</h1><p>Some <b>strong</b> <a href=\"https://example.com/\">link</a>.</p>\
                    <ul><li>One</li><li>Two</li></ul>";
        let want = "# Title\n\nSome **strong** [link](https://example.com/).\n\n- One\n- Two";
        for (text, want) in [(page, want), ("plain *text*", "plain *text*")] {
            let mut ui = open(false, None, text);
            let at = egui::pos2(300.0, 145.0);
            ui.press_at(at, egui::PointerButton::Secondary);
            ui.shot("menu");
            let item = ui
                .seen()
                .into_iter()
                .find(|s| s.label == "Convert to Markdown");
            ui.click_at(item.expect("no menu item").rect.center());
            assert_eq!(ui.text().trim_end(), want);
            let index = ui.app().active;
            assert!(crate::markdown::is_markdown(ui.app(), index), "{text}");
            // one step back
            ui.key(egui::Modifiers::COMMAND, egui::Key::Z);
            assert_eq!(ui.text(), if text == page { text } else { "" });
        }
    });
}

/// Looking at a document changes nothing in it.
#[test]
fn looking_changes_nothing() {
    isolated("preview::looking_changes_nothing", || {
        // text that looks like what the preview makes of a recording, and a
        // box in files that are not to be changed
        let fence = "```nex-recording\nkeep this\n```\n![](a.ogg)\n\n- [ ] box\n";
        for (name, read_only) in [("notes.txt", false), ("notes.md", true)] {
            let mut ui = open(false, Some(name), fence);
            ui.app().tab().view.read_only = read_only;
            ui.settle();
            let boxes = ui.seen().into_iter();
            let boxes: Vec<_> = boxes
                .filter(|s| s.role == egui::Role::CheckBox && s.rect.left() > 800.0)
                .collect();
            for b in &boxes {
                ui.click_at(b.rect.center());
            }
            let row = ui.seen().into_iter().find(|s| s.value == "box");
            let row = row.expect("the text of the box").rect;
            ui.click_at(egui::pos2(row.left() - 12.0, row.center().y));
            assert_eq!(ui.text(), fence, "{name}");
            assert!(!ui.app().doc().is_dirty(), "{name}");
        }
        // one that may be ticked, beside a recording
        let mut ui = open(false, Some("tasks.md"), "![](a.ogg)\n\n- [ ] box\n");
        let row = ui.seen().into_iter().find(|s| s.value == "box");
        let row = row.expect("the text of the box").rect;
        ui.click_at(egui::pos2(row.left() - 12.0, row.center().y));
        assert_eq!(ui.text(), "![](a.ogg)\n\n- [x] box\n");
        // the same with a block that looks like the preview's own, once the
        // text is Markdown
        let mut ui = open(false, Some("other.txt"), fence);
        let ctx = ui.h.ctx.clone();
        ui.app().doc().select(0, 0);
        ui.app().run_command(&ctx, crate::markdown::CMD_CONVERT);
        ui.settle();
        let row = ui.seen().into_iter().find(|s| s.value == "box");
        let row = row.expect("the text of the box").rect;
        ui.click_at(egui::pos2(row.left() - 12.0, row.center().y));
        assert_eq!(ui.text(), fence.replace("[ ]", "[x]"));
    });
}

/// Convert and Paste as Markdown change the selected text, and only that.
#[test]
fn only_the_selection_changes() {
    use crate::markdown::{CMD_CONVERT, CMD_PASTE};
    isolated("preview::only_the_selection_changes", || {
        let text = "one <b>two</b> three";
        let mut ui = open(false, None, text);
        let ctx = ui.h.ctx.clone();
        let run = |ui: &mut Ui, id, sel: &[(usize, usize)]| {
            let mut all = sel.iter().map(|s| nex_core::Selection {
                anchor: s.0,
                caret: s.1,
            });
            let main = all.next().unwrap();
            ui.app().doc().set_selections(main, all.collect());
            ui.app().run_command(&ctx, id);
            ui.settle();
        };
        run(&mut ui, CMD_CONVERT, &[(4, 14)]);
        assert_eq!(ui.text(), "one **two** three");
        ui.app().doc().undo();
        // several parts: neither the first alone, nor all of the document
        for id in [CMD_CONVERT, CMD_PASTE] {
            run(&mut ui, id, &[(0, 0), (4, 14)]);
            assert_eq!(ui.text(), text);
        }
        // no formatted text on the clipboard: its plain text, in one step
        ui.clipboard = "new".into();
        run(&mut ui, CMD_PASTE, &[(0, 3)]);
        assert_eq!(ui.text(), "new <b>two</b> three");
        ui.app().doc().undo();
        assert_eq!(ui.text(), text);
        // Paste RTF Content before the answer: the answer is not for that
        ui.app().doc().select(0, 0);
        ui.app().run_command(&ctx, CMD_PASTE);
        let rtf = crate::resources::cmd::IDM_EDIT_PASTE_AS_RTF;
        ui.app().run_command(&ctx, rtf);
        assert_eq!(ui.app().special_paste, Some(true));
        ui.settle();
        assert_eq!(ui.text(), format!("new{text}"));
        ui.app().doc().undo();
        // HTML without any text takes nothing away
        run(&mut ui, CMD_PASTE, &[(0, 0)]);
        ui.app().doc().undo();
        ui.app().doc().select(0, 3);
        ui.app().run_command(&ctx, CMD_PASTE);
        assert!(crate::markdown::pasted(ui.app(), &ctx, Some("<p> </p>")));
        assert_eq!(ui.text(), text);
        ui.settle();
        ui.app().doc().set_text(text);
        // the clipboard answers late: another document is in front by then
        run(&mut ui, CMD_PASTE, &[(0, 3)]);
        ui.app().doc().undo();
        ui.app().run_command(&ctx, CMD_PASTE);
        ui.app().new_document();
        ui.app().doc().insert("other");
        let html = Some("<p>late</p>");
        assert!(crate::markdown::pasted(ui.app(), &ctx, html));
        assert_eq!(ui.text(), "other");
    });
}
