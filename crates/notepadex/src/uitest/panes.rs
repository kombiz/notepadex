//! Two views side by side.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::resources::cmd::*;

/// View > Synchronize Horizontal Scrolling: the other view goes along, at
/// the distance it had.
#[test]
fn views_scroll_sideways_together() {
    isolated("panes::views_scroll_sideways_together", || {
        let paths = [("a.txt", 400), ("b.txt", 400), ("short.txt", 90)].map(|(name, len)| {
            let path = work_dir().join(name);
            std::fs::write(&path, "x".repeat(len)).unwrap();
            path
        });
        let mut ui = Ui::sized(false, &paths, egui::vec2(1000.0, 500.0));
        let ctx = ui.h.ctx.clone();
        let run = |ui: &mut Ui, id: i32| {
            ui.app().run_command(&ctx, id);
            ui.settle();
        };
        let tab = |ui: &mut Ui, name: &str| {
            let has = |t: &crate::app::Tab| t.name() == name;
            ui.app().tabs.iter().position(has).unwrap()
        };
        // scrolls the first document; where is the other one then?
        let scroll = |ui: &mut Ui, to: f32, other: &str| {
            let (a, o) = (tab(ui, "a.txt"), tab(ui, other));
            ui.app().tabs[a].view.scroll_to_left = Some(to);
            ui.settle();
            assert_eq!(ui.app().tabs[a].view.scroll_left.round(), to);
            ui.app().tabs[o].view.scroll_left.round()
        };
        for name in ["b.txt", "short.txt"] {
            let index = tab(&mut ui, name);
            ui.app().activate(index);
            run(&mut ui, IDM_VIEW_GOTO_ANOTHER_VIEW);
        }
        let first = tab(&mut ui, "a.txt");
        for (other, far) in [("b.txt", 60.0), ("short.txt", -1.0)] {
            let index = tab(&mut ui, other);
            ui.app().activate(index);
            ui.settle();
            ui.app().activate(first);
            ui.settle();
            let start = scroll(&mut ui, 10.0, other);
            assert_eq!(start, 0.0, "{other}: off");
            run(&mut ui, IDM_VIEW_SYNSCROLLH);
            let at = scroll(&mut ui, 70.0, other);
            // (a short line ends before)
            assert!(
                at == far || (far < 0.0 && at > 0.0 && at < 60.0),
                "{other}: {at}"
            );
            // and back, to where it began
            assert_eq!(scroll(&mut ui, 15.0, other), 5.0, "{other}");
            assert_eq!(scroll(&mut ui, 10.0, other), 0.0, "{other}");
            run(&mut ui, IDM_VIEW_SYNSCROLLH);
            assert_eq!(scroll(&mut ui, 30.0, other), 0.0, "{other}: off again");
        }
    });
}
