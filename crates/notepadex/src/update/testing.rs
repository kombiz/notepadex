//! A new version for the interface tests: a release whose package comes
//! from this computer, half by half.

use super::desktop::{self, Package, Release, Stored};
use super::install::Kind;
use crate::app::App;
use sha2::Digest as _;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

const VERSION: &str = "99.0.0";
const SIZE: usize = 200_000;

/// The connection of the last request.
pub struct Server(Arc<Mutex<Option<TcpStream>>>);

impl Server {
    /// Sends half of the package, for the request that came last.
    pub fn send_half(&self) {
        for _ in 0..500 {
            if let Some(s) = &mut *self.0.lock().unwrap() {
                s.write_all(&[7; SIZE / 2]).unwrap();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("nothing was asked for");
    }

    /// The next [`Server::send_half`] is for the next request.
    pub fn forget(&self) {
        *self.0.lock().unwrap() = None;
    }
}

/// Shows the updater's window with that release.
pub fn offer(app: &mut App) -> Server {
    let current: Arc<Mutex<Option<TcpStream>>> = Arc::default();
    let last = current.clone();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut s = stream.unwrap();
            let _ = s.read(&mut [0; 4096]);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\nConnection: close\r\n\r\n"
            );
            *last.lock().unwrap() = Some(s);
        }
    });
    let kinds = [
        Kind::Msi,
        Kind::WindowsZip,
        Kind::MacApp,
        Kind::LinuxTar,
        Kind::AppImage,
        Kind::Deb,
    ];
    let sha256: String = sha2::Sha256::digest([7; SIZE])
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let release = Release {
        version: VERSION.into(),
        page: crate::view_ops::RELEASES.into(),
        packages: kinds
            .iter()
            .map(|k| Package {
                name: k.file_name(VERSION),
                url: url.clone(),
                size: SIZE as u64,
                sha256: sha256.clone(),
                signed: false,
            })
            .collect(),
    };
    desktop::offer(app, release);
    Server(current)
}

/// Whether it is looking for a release, or offers one.
pub fn is_busy(app: &App) -> bool {
    app.updater.desktop.busy()
}

/// What the updater does by itself in a release build.
pub fn by_itself(app: &mut App, ctx: &egui::Context) {
    desktop::by_itself(app, ctx);
}

/// The auto-updater's entry that counts; 0 is off.
pub fn mode(app: &App) -> usize {
    desktop::mode(app)
}

/// The helper's exit code when it is to update this program.
pub fn helper() -> Option<i32> {
    desktop::help(["--finish-update".into(), "notepadex".into()].into_iter())
}

/// An update that was tried earlier and failed.
pub fn put_failed() {
    Stored::edit(|s| {
        s.installing = Some(VERSION.into());
        s.latest = Some(Release {
            version: VERSION.into(),
            page: crate::view_ops::RELEASES.into(),
            packages: Vec::new(),
        });
    });
}

/// A package that was downloaded earlier, by the user's wish.
pub fn put_ready() {
    Stored::edit(|s| {
        s.ready = Some(desktop::Ready {
            version: VERSION.into(),
            kind: Kind::LinuxTar,
            file: "package".into(),
            sha256: String::new(),
            signed: true,
            exe: crate::appimage::program().unwrap_or_default(),
            automatic: false,
        })
    });
}

pub fn is_ready() -> bool {
    Stored::read().ready.is_some_and(|r| r.version == VERSION)
}

pub fn is_skipped() -> bool {
    Stored::read().skipped.as_deref() == Some(VERSION)
}
