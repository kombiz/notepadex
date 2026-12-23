//! The command line of a second launch, taken over by the open window.

use super::driver::Ui;
use super::{isolated, work_dir};

/// The switches about files go with them; those about a window do not.
#[test]
fn a_second_launch_brings_its_switches() {
    isolated("cmdline::a_second_launch_brings_its_switches", || {
        let file = |name: &str| {
            let path = work_dir().join(name);
            std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
            path
        };
        let (first, second) = (file("first.txt"), file("second.txt"));
        let mut ui = Ui::sized(
            false,
            std::slice::from_ref(&first),
            egui::vec2(900.0, 500.0),
        );
        let mut launch = |files: &[&std::path::PathBuf], switches: &[&str]| {
            let args = files.iter().map(|f| f.as_os_str().to_owned());
            let args = switches.iter().map(Into::into).chain(args);
            let launch = crate::platform::Launch::parse(args);
            crate::cmdline::handed_over(ui.app(), &launch.files, &launch.switches);
            ui.settle();
            let index = ui.app().active;
            let language = crate::lsp::language_of(ui.app(), index).name;
            let tab = ui.app().tab();
            let path = tab.doc.path.as_ref().unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, tab.doc.sel.caret, language, tab.view.read_only)
        };
        let is =
            |name: &str, caret, language, read_only| (name.to_string(), caret, language, read_only);
        let found = launch(&[&second], &["-n2", "-c3", "-lpython", "-ro"]);
        assert_eq!(found, is("second.txt", 6, "python", true));
        // a file that is open, and nothing left of the launch before
        assert_eq!(
            launch(&[&first], &["-n3"]),
            is("first.txt", 8, "normal", false)
        );
        assert_eq!(launch(&[&first], &[]), is("first.txt", 8, "normal", false));
        // a file that does not open: the document in front stays as it is
        let gone = work_dir().join("no such file.txt");
        let found = launch(&[&gone], &["-n1", "-ro"]);
        assert_eq!(found, is("first.txt", 8, "normal", false));
        // switches of a window
        launch(
            &[&first],
            &["-notabbar", "-titleAdd=other", "-fullReadOnly"],
        );
        assert!(!ui.app().cmdline.no_tabbar && ui.app().cmdline.title_add.is_none());
        assert!(!ui.app().tab().view.read_only);
    });
}
