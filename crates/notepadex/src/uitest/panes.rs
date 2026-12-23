//! Two views side by side.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::resources::cmd::*;

/// Scrolling down leaves the text where it is sideways, in both views.
#[test]
fn views_scroll_both_ways_together() {
    isolated("panes::views_scroll_both_ways_together", || {
        let paths = ["a.txt", "b.txt"].map(|name| {
            let path = work_dir().join(name);
            std::fs::write(&path, format!("{}\n", "x".repeat(400)).repeat(200)).unwrap();
            path
        });
        let mut ui = Ui::sized(false, &paths, egui::vec2(1000.0, 500.0));
        let ctx = ui.h.ctx.clone();
        ui.app().run_command(&ctx, IDM_VIEW_GOTO_ANOTHER_VIEW);
        ui.settle();
        ui.app().activate(0);
        ui.settle();
        for id in [IDM_VIEW_SYNSCROLLH, IDM_VIEW_SYNSCROLLV] {
            ui.app().run_command(&ctx, id);
            ui.settle();
        }
        ui.app().tabs[0].view.scroll_to_left = Some(60.0);
        ui.settle();
        for line in [1, 30] {
            ui.app().tabs[0].view.scroll_to_line = Some(line);
            for _ in 0..60 {
                ui.frame();
            }
            let place = |t: &crate::app::Tab| (t.view.visible_lines.0, t.view.scroll_left.round());
            let places: Vec<_> = ui.app().tabs.iter().map(place).collect();
            assert_eq!(places, [(line, 60.0); 2]);
        }
    });
}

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
            // never past the end of its text, not for a frame either
            let index = tab(&mut ui, other);
            for to in [150.0, 200.0, 250.0] {
                ui.app().tabs[first].view.scroll_to_left = Some(to);
                for _ in 0..4 {
                    ui.frame();
                    let left = ui.app().tabs[index].view.scroll_left;
                    let len = ui.app().tabs[index].doc.line_text(0).chars().count() as f32;
                    assert!(left < len - 20.0, "{other}: {left}");
                }
            }
            scroll(&mut ui, 10.0, other);
            run(&mut ui, IDM_VIEW_SYNSCROLLH);
            assert_eq!(scroll(&mut ui, 30.0, other), 0.0, "{other}: off again");
        }
    });
}
