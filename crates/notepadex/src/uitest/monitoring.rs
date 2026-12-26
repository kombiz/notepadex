//! View > Monitoring and `-monitor`, on a document with unsaved changes.

use super::driver::Ui;
use super::{isolated, work_dir};
use crate::resources::cmd::IDM_VIEW_MONITORING;

/// The next change of the file would replace the changes, so monitoring does
/// not start, and says why.
#[test]
fn changes_are_not_monitored_away() {
    isolated("monitoring::changes_are_not_monitored_away", || {
        let path = nex_core::fs::canonicalize(&work_dir())
            .unwrap()
            .join("text.txt");
        std::fs::write(&path, "one\n").unwrap();
        let mut ui = Ui::sized(false, std::slice::from_ref(&path), egui::vec2(900.0, 500.0));
        let ctx = ui.h.ctx.clone();
        let menu = |ui: &mut Ui| ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        // a second launch with -monitor, as the open window gets it
        let launch = |ui: &mut Ui| {
            let request = nex_session::instance::Request {
                files: vec![path.display().to_string()],
                add_folders: false,
                switches: vec!["-monitor".into()],
            };
            crate::cmdline::handed_over(ui.app(), request);
        };
        let ways: [(&str, &dyn Fn(&mut Ui)); 2] = [("menu", &menu), ("-monitor", &launch)];
        for (way, start) in ways {
            ui.app().doc().replace_range(0, 0, "my ");
            start(&mut ui);
            ui.settle();
            let view = &ui.app().tab().view;
            assert!(!view.monitoring && !view.read_only, "{way}");
            assert_eq!(ui.dialogs(), ["Monitoring problem"], "{way}");
            let ok = ui.seen().into_iter().find(|s| s.label == "OK").unwrap();
            ui.click_at(ok.rect.center());
            assert_eq!(ui.text(), "my one\n", "{way}");

            // without changes it starts
            ui.app().doc().undo();
            ui.app().doc().mark_clean();
            start(&mut ui);
            ui.settle();
            let view = &ui.app().tab().view;
            assert!(view.monitoring && view.read_only, "{way}");
            ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        }
    });
}
