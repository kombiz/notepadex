//! The command line of a second launch, taken over by the open window.

use super::driver::Ui;
use super::{isolated, work_dir};

/// The switches about files go with them; those about a window do not.
#[test]
fn a_second_launch_brings_its_switches() {
    use crate::resources::cmd::IDM_VIEW_MONITORING;
    isolated("launch::a_second_launch_brings_its_switches", || {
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
        let launch = |ui: &mut Ui, files: &[&std::path::PathBuf], switches: &[&str]| {
            let args = files.iter().map(|f| f.as_os_str().to_owned());
            let args = switches.iter().map(Into::into).chain(args);
            let launch = crate::platform::Launch::parse(args);
            let request = nex_session::instance::Request {
                files: launch
                    .files
                    .iter()
                    .map(|f| f.display().to_string())
                    .collect(),
                add_folders: launch.folders_as_workspace,
                switches: launch.switches,
            };
            crate::cmdline::handed_over(ui.app(), request);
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
        let found = launch(&mut ui, &[&second], &["-n2", "-c3", "-lpython", "-ro"]);
        assert_eq!(found, is("second.txt", 6, "python", true));
        // a file that is open, and nothing left of the launch before
        assert_eq!(
            launch(&mut ui, &[&first], &["-n3"]),
            is("first.txt", 8, "normal", false)
        );
        assert_eq!(
            launch(&mut ui, &[&first], &[]),
            is("first.txt", 8, "normal", false)
        );
        // a file that does not open: the document in front stays as it is
        let gone = work_dir().join("no such file.txt");
        let found = launch(&mut ui, &[&gone], &["-n1", "-ro"]);
        assert_eq!(found, is("first.txt", 8, "normal", false));
        // changes that monitoring would lose, from the command line and the
        // menu; it says so
        ui.app().doc().replace_range(0, 0, "my ");
        let ctx = ui.h.ctx.clone();
        for menu in [false, true] {
            match menu {
                false => drop(launch(&mut ui, &[&first], &["-monitor"])),
                true => ui.app().run_command(&ctx, IDM_VIEW_MONITORING),
            }
            ui.settle();
            assert!(!ui.app().tab().view.monitoring && !ui.app().tab().view.read_only);
            assert_eq!(ui.dialogs(), ["Monitoring problem"], "{menu}");
            let ok = ui.seen().into_iter().find(|s| s.label == "OK").unwrap();
            ui.click_at(ok.rect.center());
        }
        ui.app().doc().undo();
        ui.app().doc().mark_clean();
        launch(&mut ui, &[&first], &["-monitor"]);
        assert!(ui.app().tab().view.monitoring && ui.app().tab().view.read_only);
        ui.app().run_command(&ctx, IDM_VIEW_MONITORING);
        // a session file that opens by its name brings other documents; one
        // that is open under another name of its folder keeps its tab (on
        // Windows that is a short name, as GitHub's folder for this test has)
        #[cfg(unix)]
        let second = {
            let link = work_dir().join("link");
            std::os::unix::fs::symlink(work_dir(), &link).unwrap();
            link.join("second.txt")
        };
        let xml = format!(
            r#"<NotepadPlus><Session activeView="0"><mainView activeIndex="0"><File filename="{}" /></mainView></Session></NotepadPlus>"#,
            second.display()
        );
        let session = work_dir().join("a.session");
        std::fs::write(&session, xml).unwrap();
        let page = ui.app().dialogs.preference_page_mut("MISC.");
        page.set_text("IDC_EDIT_SESSIONFILEEXT", "session");
        ui.app().tab().view.read_only = false;
        let found = launch(&mut ui, &[&session], &["-n2", "-lcpp"]);
        assert_eq!((found.0.as_str(), found.2), ("second.txt", "python"));
        assert_eq!(ui.app().tabs.len(), 2);
        // switches of a window
        launch(
            &mut ui,
            &[&first],
            &["-notabbar", "-titleAdd=other", "-fullReadOnly"],
        );
        assert!(!ui.app().cmdline.no_tabbar && ui.app().cmdline.title_add.is_none());
        assert!(!ui.app().tab().view.read_only);
    });
}

/// The switches reach a file on a server too: one that is open already, and
/// one that is still on its way.
#[test]
fn switches_for_a_file_on_a_server() {
    isolated("launch::switches_for_a_file_on_a_server", || {
        // the folder of the copies has another name too, as a home folder
        // behind a link has
        #[cfg(unix)]
        {
            let real = work_dir().join("copies");
            std::fs::create_dir_all(&real).unwrap();
            let link = work_dir().join("link");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            // SAFETY: this process runs this test only, and no thread of it
            // reads the environment yet.
            unsafe { std::env::set_var("NOTEPADEX_SFTP_CACHE", link) };
        }
        let url = "sftp://me@nowhere.invalid/home/me/a.txt";
        let (server, remote) = crate::sftp::parse_url(url).unwrap();
        let copy = crate::sftp::local_path(&crate::sftp::cache_root(), &server, &remote);
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::write(&copy, "one\ntwo\nthree\n").unwrap();
        let mut ui = Ui::sized(false, std::slice::from_ref(&copy), egui::vec2(900.0, 500.0));
        let copy = ui.app().tab().doc.path.clone().unwrap();
        ui.app().new_document();
        let launch = |ui: &mut Ui, url: &str, switches: &[&str]| {
            let request = nex_session::instance::Request {
                files: vec![url.into()],
                add_folders: false,
                switches: switches.iter().map(ToString::to_string).collect(),
            };
            crate::cmdline::handed_over(ui.app(), request);
            ui.settle();
        };
        launch(&mut ui, url, &["-n2", "-c3", "-ro"]);
        let tab = ui.app().tab();
        assert_eq!(tab.doc.path.as_ref(), Some(&copy));
        assert_eq!((tab.doc.sel.caret, tab.view.read_only), (6, true));

        // on its way: they wait with it (nothing is fetched here)
        let later = copy.with_file_name("b.txt");
        ui.app().sftp.opening.insert(later.clone(), Vec::new());
        launch(&mut ui, &url.replace("a.txt", "b.txt"), &["-n3"]);
        assert_eq!(ui.app().sftp.opening[&later].len(), 1);
        assert_eq!(ui.app().tab().doc.sel.caret, 6);

        // so do those of a copy that is gone, by the folder's other name
        let root = nex_core::ssh::cache_root();
        let gone = crate::sftp::local_path(&root, &server, "/home/me/b.txt");
        launch(&mut ui, &gone.to_string_lossy(), &["-ro"]);
        assert_eq!(ui.app().sftp.opening[&later].len(), 2);

        // a tab of an earlier session has the folder's other name: it is the
        // one that opens, with its edits
        let kept = crate::sftp::local_path(&root, &server, "/home/me/c.txt");
        let mut doc = nex_core::Document::from_bytes(b"one\ntwo\nthree\n");
        doc.path = Some(kept);
        doc.mark_dirty();
        ui.app().push_tab(doc, String::new());
        let id = ui.app().tab().id;
        ui.app().new_document();
        launch(&mut ui, &url.replace("a.txt", "c.txt"), &["-n3", "-ro"]);
        assert_eq!(ui.app().sftp.opening.len(), 1, "nothing else is fetched");
        let tab = ui.app().tab();
        assert_eq!((tab.id, tab.doc.is_dirty()), (id, true));
        assert_eq!((tab.doc.sel.caret, tab.view.read_only), (8, true));

        // with a tab for each name, the one that was not sent is the one
        // that was saved, and the one of just that name opens
        #[cfg(unix)]
        {
            let real = copy.with_file_name("c.txt");
            let mut doc = nex_core::Document::from_bytes(b"other\n");
            doc.path = Some(real.clone());
            ui.app().push_tab(doc, String::new());
            let second = ui.app().tab().id;
            let first = ui.app().tabs.iter().position(|t| t.id == id).unwrap();
            ui.app().tabs[first].doc.mark_clean();
            crate::sftp::conn::mark_unsent(ui.app(), &real);
            assert!(ui.app().tab().doc.is_dirty());
            assert!(!ui.app().tabs[first].doc.is_dirty());
            ui.app().new_document();
            launch(&mut ui, &url.replace("a.txt", "c.txt"), &[]);
            assert_eq!(ui.app().tab().id, second);
        }
    });
}
