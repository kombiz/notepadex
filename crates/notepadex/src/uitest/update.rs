//! ? > Update NotepadEX: the window that downloads a new version.

use super::driver::Ui;
use crate::update::testing;
use egui::accesskit::Role;
use std::time::{Duration, Instant};

const TITLE: &str = "Update NotepadEX";

/// Whether the updater's window, or its field of the status bar, says it.
fn shows(ui: &Ui, text: &str) -> bool {
    ui.seen()
        .iter()
        .any(|s| s.label.contains(text) || s.value.contains(text))
}

fn press(ui: &mut Ui, button: &str) {
    let at = ui
        .seen()
        .into_iter()
        .find(|s| s.role == Role::Button && s.label == button && s.enabled)
        .unwrap_or_else(|| panic!("no button {button:?}"));
    ui.click_at(at.rect.center());
}

fn wait(ui: &mut Ui, text: &str) {
    let started = Instant::now();
    while !shows(ui, text) {
        assert!(started.elapsed() < Duration::from_secs(20), "no {text:?}");
        std::thread::sleep(Duration::from_millis(20));
        ui.settle();
    }
}

/// The download goes on in the status bar while the document is edited,
/// and nothing closes on its own.
#[test]
fn stays_out_of_the_way() {
    super::isolated("update::stays_out_of_the_way", || {
        let mut ui = Ui::sized(true, &[], egui::vec2(1200.0, 700.0));
        let server = testing::offer(ui.app());
        ui.settle();
        assert!(shows(&ui, "NotepadEX v99.0.0 is available"));
        press(&mut ui, "Update");
        assert!(
            !ui.dialogs().iter().any(|d| d == TITLE),
            "the window closes"
        );
        server.send_half();
        wait(&mut ui, "Update 50%");
        ui.click_at(egui::pos2(500.0, 300.0));
        ui.type_text("still typing");
        assert_eq!(ui.text(), "still typing");
        // cancelled from the status bar
        press(&mut ui, "Update 50%");
        wait(&mut ui, "Downloading NotepadEX v99.0.0");
        press(&mut ui, "Cancel");
        assert!(!shows(&ui, "Update 50%"));

        server.forget();
        let server = testing::offer(ui.app());
        ui.settle();
        press(&mut ui, "Update");
        server.send_half();
        server.send_half();
        ui.window.clear();
        wait(&mut ui, "Update ready");
        assert!(testing::is_ready());
        ui.click_at(egui::pos2(500.0, 300.0));
        ui.type_text(", still");
        assert_eq!(ui.text(), "still typing, still");
        assert!(!ui.window.iter().any(|c| c == "Close"), "{:?}", ui.window);

        press(&mut ui, "Update ready");
        wait(&mut ui, "installed after you quit");
        press(&mut ui, "Skip This Version");
        assert!(testing::is_skipped() && !testing::is_ready());
        assert!(!shows(&ui, "Update ready"));
    });
}

/// This is a fork: no release of upstream is looked for, offered or
/// installed, whatever was chosen or downloaded before.
#[test]
fn a_fork_offers_no_release() {
    super::isolated("update::a_fork_offers_no_release", || {
        let mut ui = Ui::sized(false, &[], egui::vec2(1200.0, 700.0));
        let ctx = ui.h.ctx.clone();
        ui.app()
            .run_command(&ctx, crate::resources::cmd::IDM_UPDATE_NPP);
        assert!(!testing::is_busy(ui.app()), "it looks for a release");
        ui.settle();
        assert!(shows(&ui, "This is a fork's build"));
        assert_eq!(cfg!(target_os = "linux"), shows(&ui, "notepadex-update"));
        ui.shot("update-fork");

        testing::put_failed();
        testing::by_itself(ui.app(), &ctx);
        assert!(!testing::is_busy(ui.app()), "an old update is offered");
        testing::put_ready();
        assert_eq!(testing::helper(), Some(1));
        super::take_outside();
        for choice in 0..3 {
            let page = ui.app().dialogs.preference_page_mut("MISC.");
            page.selected.insert("IDC_COMBO_AUTOUPDATE".into(), choice);
            assert_eq!(testing::mode(ui.app()), 0);
            crate::update::on_exit(ui.app());
            let asked = super::take_outside();
            assert!(!asked.iter().any(|a| a == "update"), "{asked:?}");
        }
    });
}
