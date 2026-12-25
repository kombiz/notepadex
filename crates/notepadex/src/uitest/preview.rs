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

#[test]
fn lines_have_room() {
    isolated("preview::lines_have_room", || {
        for dark in [false, true] {
            let mut ui = open(dark, Some("fixes.md"), TEXT);
            for _ in 0..20 {
                ui.frame();
            }
            ui.shot(if dark {
                "preview-dark"
            } else {
                "preview-light"
            });
        }
    });
}
