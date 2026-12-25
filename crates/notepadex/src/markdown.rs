//! Beyond Notepad++: View > Markdown Preview, the active Markdown document
//! rendered beside the editor as it is typed (headings, lists, tables,
//! task lists, code blocks, quotes and links), as in Zed and VS Code, with
//! its pictures (md_images), its math (md_math) and its Mermaid diagrams
//! (md_mermaid).

use crate::app::App;
use egui::Ui;

pub const CMD_MARKDOWN_PREVIEW: i32 = 900_500;

/// Makes Markdown of the selection, or of the whole document.
pub const CMD_CONVERT: i32 = 900_501;
/// Pastes formatted text (HTML) as Markdown.
pub const CMD_PASTE: i32 = 900_502;

pub fn handles(id: i32) -> bool {
    (CMD_MARKDOWN_PREVIEW..=CMD_PASTE).contains(&id)
}

/// In the editor's context menu, and in the palette under "Edit: ".
pub const EDITS: [(&str, i32); 2] = [
    ("Convert to Markdown", CMD_CONVERT),
    ("Paste as Markdown", CMD_PASTE),
];

pub fn run(app: &mut App, ctx: &egui::Context, id: i32) {
    if id == CMD_MARKDOWN_PREVIEW {
        app.panels.toggle(crate::panels::Panel::MarkdownPreview);
        return;
    }
    if let Some(why) = not_editable(app) {
        app.notify(ctx, why);
        return;
    }
    if id == CMD_PASTE {
        // (one at a time, as in `edit_ops`)
        if app.special_paste.is_none() {
            app.markdown.pasting = Some(Target::of(app));
            app.special_paste = Some(true);
            crate::platform::request_special_paste(ctx, true);
        }
        return;
    }
    let doc = &mut app.tab().doc;
    let part = !doc.sel.is_empty();
    let (from, to) = match part {
        true => (doc.sel.start(), doc.sel.end()),
        false => (0, doc.len_chars()),
    };
    let text = doc.slice(from, to);
    let is_html = looks_like_html(&text);
    if is_html {
        let new = from_html(&text);
        if new.trim().is_empty() {
            app.notify(ctx, NOTHING);
            return;
        }
        doc.replace_range(from, to, &new);
        app.tab().view.reveal_caret = true;
    }
    // (the menu had the keyboard)
    app.tab().view.focus = true;
    if !part {
        // the colours, keys and live editing of a file named .md
        let index = app.active.min(app.tabs.len() - 1);
        if !is_markdown(app, index) {
            if let Some(markdown) = nex_core::lang::by_zed_name("markdown") {
                let id = app.tabs[index].id;
                app.lsp.chosen.insert(id, markdown);
            }
        }
    }
    app.notify(
        ctx,
        match (is_html, part) {
            (true, _) => "Converted from HTML to Markdown",
            (false, false) => "This document is Markdown now",
            (false, true) => "The selection does not begin with an HTML tag: nothing to convert",
        },
    );
}

const NOTHING: &str = "There is no text in this HTML";

/// Whether tab `index` shows its text, and not the pages, picture, bytes or
/// board that it stands for.
fn shows_text(app: &App, index: usize) -> bool {
    !(app.tabs[index].doc.is_outside()
        || crate::pdf_view::shows(app, index)
        || crate::image_view::shows(app, index)
        || crate::hex_view::shows(app, index)
        || crate::huge_view::shows(app, index)
        || crate::canvas::shows(app, index)
        || crate::diagram::shows(app, index)
        || crate::umlet::shows(app, index)
        || crate::kanban::shows(app, index)
        || crate::log_viewer::shows(app, index)
        || crate::help::shows(app, index)
        || crate::merge::shows(app, index)
        || crate::folder_compare::shows(app, index))
}

/// Why Convert and Paste cannot change the document in front.
fn not_editable(app: &mut App) -> Option<&'static str> {
    let index = app.active.min(app.tabs.len() - 1);
    if !shows_text(app, index) {
        return Some("There is no text to edit here");
    }
    let tab = app.tab();
    if tab.view.read_only {
        return Some("The document is read-only");
    }
    let several = tab.doc.has_multiple() || tab.view.rect.is_some();
    several.then_some("Select one part of the text, not several")
}

/// The place a paste was asked for.
#[derive(Clone, Copy, PartialEq)]
struct Target {
    tab: u64,
    lineage: u64,
    revision: u64,
    sel: nex_core::Selection,
}

impl Target {
    fn of(app: &mut App) -> Target {
        let tab = app.tab();
        Target {
            tab: tab.id,
            lineage: tab.doc.lineage(),
            revision: tab.doc.revision(),
            sel: tab.doc.sel,
        }
    }
}

/// The clipboard's HTML is there. False when it was not asked for as
/// Markdown ([`CMD_PASTE`]); else it is pasted, where that was asked for.
/// Without any HTML the plain text is pasted as always.
pub fn pasted(app: &mut App, ctx: &egui::Context, html: Option<&str>) -> bool {
    let Some(target) = app.markdown.pasting.take() else {
        return false;
    };
    if Target::of(app) != target {
        app.notify(ctx, "Not pasted: the document in front changed meanwhile");
    } else if let Some(why) = not_editable(app) {
        app.notify(ctx, why);
    } else if let Some(html) = html {
        let text = from_html(html);
        if text.trim().is_empty() {
            app.notify(ctx, NOTHING);
            return true;
        }
        let tab = app.tab();
        let sel = tab.doc.sel;
        tab.doc
            .replace_range(sel.start(), sel.end(), text.trim_end());
        tab.view.reveal_caret = true;
        tab.view.focus = true;
    } else {
        app.tab().view.focus = true;
        if crate::platform::IS_WEB {
            // (a browser pastes text only when its own keys are pressed)
            app.notify(ctx, "No formatted text on the clipboard: press Ctrl+V");
        } else {
            crate::editor::request_paste(ctx);
        }
    }
    true
}

/// Whether `text` begins like a web page, or a part of one. (Not XML of
/// another kind.)
fn looks_like_html(text: &str) -> bool {
    let mut rest = text.trim_start();
    while let Some(comment) = rest.strip_prefix("<!--") {
        let Some((_, after)) = comment.split_once("-->") else {
            return false;
        };
        rest = after.trim_start();
    }
    let page = "<!doctype html";
    if rest
        .get(..page.len())
        .is_some_and(|h| h.eq_ignore_ascii_case(page))
    {
        return true;
    }
    let Some(tag) = rest.strip_prefix('<') else {
        return false;
    };
    // (`p:item` and `p-item` are no `p`)
    let Some(end) = tag.find(|c: char| c.is_whitespace() || c == '>' || c == '/') else {
        return false;
    };
    [
        "html",
        "head",
        "body",
        "meta",
        "div",
        "p",
        "span",
        "a",
        "b",
        "i",
        "em",
        "strong",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "ul",
        "ol",
        "li",
        "table",
        "tr",
        "td",
        "blockquote",
        "pre",
        "code",
        "br",
        "hr",
        "img",
        "section",
        "article",
        "main",
        "font",
        "header",
        "footer",
        "nav",
        "aside",
        "figure",
        "details",
        "summary",
        "dl",
        "dt",
        "dd",
        "u",
        "s",
        "del",
        "ins",
        "mark",
        "small",
        "sub",
        "sup",
        "center",
    ]
    .iter()
    .any(|name| tag[..end].eq_ignore_ascii_case(name))
}

/// HTML as Markdown, without what only a file has: a title beside the text,
/// and pictures inside it. The white space around it stays.
fn from_html(html: &str) -> String {
    let convert = || {
        let root = nex_convert::dom::from_html(html);
        let mut document = nex_convert::html::read(&root);
        // a title block is part of the text here, not what a file says of
        // itself
        let meta = std::mem::take(&mut document.meta);
        let words = |text: String| vec![nex_convert::Inline::Text(text)];
        let authors = (!meta.authors.is_empty()).then(|| meta.authors.join(", "));
        let mut top: Vec<_> = (meta.title.into_iter())
            .map(|t| nex_convert::Block::Heading {
                level: 1,
                id: String::new(),
                text: words(t),
            })
            .collect();
        let under = authors.into_iter().chain(meta.date);
        top.extend(under.map(|t| nex_convert::Block::Para(words(t))));
        document.blocks.splice(0..0, top);
        // (a picture inside the HTML is no address to keep)
        document.each_image(&mut |i| {
            if i.src.starts_with("data:") {
                i.src.clear();
            }
        });
        let import = nex_convert::Import {
            document,
            media: Vec::new(),
        };
        import.to_markdown(&|_| String::new())
    };
    let Some(text) = deep(convert) else {
        return html.to_string();
    };
    let inner = html.trim();
    let from = html.len() - html.trim_start().len();
    let (before, after) = (&html[..from], &html[from + inner.len()..]);
    format!("{before}{}{after}", text.trim())
}

/// `work` with a stack for lists and quotes that lie deep in each other.
/// None when it failed.
fn deep(work: impl FnOnce() -> String + Send) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::thread::scope(|s| {
        let deep = std::thread::Builder::new().stack_size(32 << 20);
        deep.spawn_scoped(s, work).ok()?.join().ok()
    });
    #[cfg(target_arch = "wasm32")]
    Some(work())
}

pub const TITLE: &str = "Markdown Preview";

/// The most bytes of a document that is not Markdown: it is read anew in
/// every frame.
const MOST_OF_OTHERS: usize = 200 << 10;

/// How high a line of the preview is, in sizes of its font.
const LINE_HEIGHT: f32 = 1.5;

#[derive(Default)]
pub struct Preview {
    cache: egui_commonmark::CommonMarkCache,
    /// The formatted text of the clipboard was asked for, as Markdown.
    pasting: Option<Target>,
}

/// Whether tab `index` holds Markdown: by its extension, or its language
/// (the Markdown user-defined language, or an extension's).
pub fn is_markdown(app: &App, index: usize) -> bool {
    let tab = &app.tabs[index];
    let by_ext = tab
        .doc
        .path
        .as_deref()
        .and_then(|p| p.extension())
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| {
            matches!(
                e.as_str(),
                "md" | "markdown" | "mdown" | "mkd" | "mkdn" | "mdx"
            )
        });
    by_ext
        || crate::lsp::language_of(app, index)
            .name
            .to_ascii_lowercase()
            .contains("markdown")
}

pub fn panel_ui(app: &mut App, ui: &mut Ui) {
    // the panel keeps its size whatever it shows: a wide table must not
    // push its dock wider, frame after frame
    let room = ui.available_rect_before_wrap();
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
    inside.set_clip_rect(room.intersect(ui.clip_rect()));
    preview_ui(app, &mut inside);
    ui.allocate_rect(room, egui::Sense::hover());
}

/// The buttons over the preview.
fn bar(app: &mut App, ui: &mut Ui, text: &str) {
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let size = egui::vec2(ui.available_width(), 26.0);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.add_space(8.0);
        let copy = ui.button("Copy").on_hover_text(
            "Copies all of it with its formatting, for a mail or a word processor. \
             Where only text goes, it is the Markdown.",
        );
        if copy.clicked() {
            let html = to_html(text);
            crate::platform::copy_formats(ui.ctx(), text, None, Some(&html));
            app.notify(ui.ctx(), "Copied with its formatting");
        }
    });
}

/// `text` as HTML for the clipboard. Pictures are their description, as the
/// program that gets it cannot open them.
fn to_html(text: &str) -> String {
    struct Plain;
    impl nex_convert::html_out::Page for Plain {
        fn code(&mut self, _lang: &str, _text: &str) -> Option<String> {
            None
        }
        fn diagram(&mut self, source: &str) -> String {
            format!("<pre>{}</pre>", nex_convert::esc(source))
        }
        fn image(&mut self, image: &nex_convert::Image) -> String {
            nex_convert::esc(&image.alt)
        }
    }
    let convert = || {
        let doc = nex_convert::markdown::read(text);
        let assets = nex_convert::Assets {
            images: &Default::default(),
            diagram: &|_| Err(String::new()),
            svg_to_png: &|_, _| Err(String::new()),
            to_png: &|_| Err(String::new()),
            fallback_title: "",
            now: "",
        };
        let out = nex_convert::html_out::fragment(&doc, &assets, &mut Plain);
        // the properties over the text, which the preview shows as a table
        let front = crate::front_matter::read(text);
        let rows = front.iter().flat_map(|f| &f.entries).map(|e| {
            let (key, value) = (&e.key, crate::note_props::shown(&e.shape));
            let [key, value] = [key, &value].map(|s| nex_convert::esc(s));
            format!("<tr><td>{key}</td><td>{value}</td></tr>")
        });
        let rows: String = rows.collect();
        let table = match rows.is_empty() {
            true => String::new(),
            false => format!("<table>{rows}</table>"),
        };
        table + &String::from_utf8_lossy(&out.bytes)
    };
    deep(convert).unwrap_or_else(|| format!("<pre>{}</pre>", nex_convert::esc(text)))
}

fn preview_ui(app: &mut App, ui: &mut Ui) {
    let index = crate::views::document_index(app, app.active.min(app.tabs.len() - 1));
    if crate::note_query::ui::is_base(app, index) {
        base_ui(app, ui, index);
        return;
    }
    // any text can be looked at, also one that has no file yet
    let markdown = is_markdown(app, index);
    let doc = &app.tabs[index].doc;
    let problem = if doc.is_outside() || !markdown && !shows_text(app, index) {
        Some("This tab has no text to show as Markdown.")
    } else if !markdown && doc.len_bytes() > MOST_OF_OTHERS {
        Some("This file is too large to be shown as Markdown.")
    } else {
        None
    };
    if let Some(problem) = problem {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(problem);
        });
        return;
    }
    // a box is ticked in a Markdown document only: another one is looked at
    let writes = markdown && !app.tabs[index].view.read_only;
    let text = app.tabs[index].doc.text();
    bar(app, ui, &text);
    let id = egui::Id::unique(("markdown_preview", app.tabs[index].id));
    crate::md_images::install(ui.ctx());
    // a font with a bold, which the window's has not (umlet/paint.rs)
    crate::umlet::paint::fonts::look_up(ui.ctx());
    let faces = crate::umlet::paint::families(ui.ctx());
    // a picture's path is relative to the document's folder
    let base = crate::md_images::base_uri(app.tabs[index].doc.path.as_deref());
    // the front matter shows as a table of properties
    let front = crate::front_matter::read(&text);
    let body_at = front.as_ref().map_or(0, |f| {
        text.split_inclusive('\n')
            .take(f.close + 1)
            .map(str::len)
            .sum()
    });
    // a recording is a block of its own, which shows its player
    let (body, sounds) = match markdown {
        true => with_players(&text[body_at..]),
        false => (text[body_at..].to_string(), Vec::new()),
    };
    let mut text_mut = body.clone();
    let players = std::rc::Rc::new(Players::new(app, index, &base));
    let queries = std::rc::Rc::new(crate::note_query::ui::Blocks::new(app, index));
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 20,
                    right: 20,
                    top: 0,
                    bottom: 14,
                })
                .show(ui, |ui| {
                    // headings larger than the text, and strong text
                    // stronger than the rest (the window's styles have
                    // all texts alike)
                    let body = ui
                        .style()
                        .text_styles
                        .get(&egui::TextStyle::Body)
                        .map_or(13.0, |f| f.size)
                        .max(13.0);
                    let style = ui.style_mut();
                    for (ts, size) in [
                        (egui::TextStyle::Body, body),
                        (egui::TextStyle::Heading, body * 1.9),
                        (egui::TextStyle::Monospace, body),
                    ] {
                        if let Some(f) = style.text_styles.get_mut(&ts) {
                            f.size = size;
                        }
                    }
                    // the room between lines and blocks
                    // (vendor/egui_commonmark: NOTEPADEX.md)
                    let line = egui::FontId::proportional(LINE_HEIGHT);
                    style
                        .text_styles
                        .insert(egui::TextStyle::Name("markdown-line".into()), line);
                    style.spacing.item_spacing.y = 0.0;
                    // (the window has one font for all of its texts)
                    style.override_font_id = None;
                    if let Some([regular, bold]) = faces {
                        for ts in [egui::TextStyle::Body, egui::TextStyle::Heading] {
                            if let Some(f) = style.text_styles.get_mut(&ts) {
                                f.family = regular.clone();
                            }
                        }
                        let bold = egui::FontId::new(body, bold);
                        style
                            .text_styles
                            .insert(egui::TextStyle::Name("markdown-bold".into()), bold);
                    }
                    let dark = ui.visuals().dark_mode;
                    ui.visuals_mut().widgets.active.fg_stroke.color = if dark {
                        egui::Color32::WHITE
                    } else {
                        egui::Color32::BLACK
                    };
                    if let Some(f) = &front {
                        crate::note_props::preview_ui(ui, f);
                    }
                    // the task list boxes can be ticked: the document follows
                    let math = |ui: &mut Ui, tex: &str, inline: bool| {
                        crate::md_math::show(ui, tex, inline)
                    };
                    let math_block =
                        |ui: &mut Ui, tex: String| crate::md_math::show(ui, &tex, false);
                    let mermaid =
                        |ui: &mut Ui, source: String| crate::md_mermaid::show(ui, &source);
                    let html_base = base.clone();
                    let html = move |ui: &mut Ui, html: &str| html_block(ui, html, &html_base);
                    let block = |lang: &'static str| {
                        let queries = queries.clone();
                        move |ui: &mut Ui, src: String| queries.show(ui, lang, &src)
                    };
                    let shown = players.clone();
                    let sound = move |ui: &mut Ui, src: String| shown.show(ui, src.trim());
                    let (dataview, query, base_block) =
                        (block("dataview"), block("query"), block("base"));
                    let viewer = egui_commonmark::CommonMarkViewer::new()
                        .default_implicit_uri_scheme(base.clone())
                        .max_image_width(Some(ui.available_width().max(16.0) as usize))
                        .render_math_fn(Some(&math))
                        .render_codeblock_fn("math", Some(&math_block))
                        .render_codeblock_fn("latex", Some(&math_block))
                        .render_codeblock_fn(SOUND, Some(&sound))
                        .render_codeblock_fn("mermaid", Some(&mermaid))
                        .render_codeblock_fn("dataview", Some(&dataview))
                        .render_codeblock_fn("query", Some(&query))
                        .render_codeblock_fn("base", Some(&base_block))
                        .render_html_fn(Some(&html));
                    let cache = &mut app.markdown.cache;
                    if writes {
                        viewer.show_mut(ui, cache, &mut text_mut);
                    } else {
                        viewer.show(ui, cache, &text_mut);
                    }
                });
        });
    let ctx = ui.ctx().clone();
    players.finish(app, &ctx);
    // (compared before the recordings are put back, which is no edit)
    let edited = text_mut != body;
    let text_mut = if sounds.is_empty() {
        text_mut
    } else {
        without_players(&text_mut, &sounds)
    };
    if edited {
        let doc = &mut app.tabs[index].doc;
        // a task box: with its repeat and dates
        if let Some(line) = crate::todo::ticked_line(&text, &text_mut) {
            let pos = doc.line_start(line);
            crate::todo::tick_in(doc, pos);
            return;
        }
        let caret = doc.sel.caret;
        doc.set_text(&format!("{}{text_mut}", &text[..body_at]));
        doc.set_caret(caret.min(doc.len_chars()), false);
    }
    let ctx = ui.ctx().clone();
    queries.finish(app, &ctx);
}

/// The recordings of the previewed note, while it is drawn.
struct Players {
    theme: crate::theme::Theme,
    #[cfg(not(target_arch = "wasm32"))]
    desktop: Desktop,
}

#[cfg(not(target_arch = "wasm32"))]
struct Desktop {
    base: String,
    index: usize,
    tab: u64,
    writable: bool,
    audio: std::cell::RefCell<crate::note_audio::NoteAudio>,
    cues: std::sync::Arc<Vec<crate::note_audio::transcript::Cue>>,
    /// The link and file of a player that was asked for something.
    asked: std::cell::RefCell<Option<(String, std::path::PathBuf, crate::note_audio::Act)>>,
}

impl Players {
    fn new(app: &mut App, index: usize, base: &str) -> Players {
        #[cfg(target_arch = "wasm32")]
        let _ = (index, base);
        Players {
            theme: app.theme,
            #[cfg(not(target_arch = "wasm32"))]
            desktop: {
                let tab = &app.tabs[index];
                let audio = &mut app.note_audio;
                audio.tab = tab.id;
                let cues = audio.cues(tab.id, &tab.doc);
                for c in cues.iter() {
                    app.markdown.cache.add_link_hook(&c.url);
                }
                Desktop {
                    base: base.to_string(),
                    index,
                    tab: tab.id,
                    writable: !tab.view.read_only,
                    audio: std::mem::take(audio).into(),
                    cues,
                    asked: None.into(),
                }
            },
        }
    }

    /// The player of the recording `src`.
    fn show(&self, ui: &mut Ui, src: &str) {
        let t = &self.theme;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) =
            crate::md_images::local_path(&crate::md_images::resolve(src, &self.desktop.base))
        {
            let d = &self.desktop;
            let size = egui::vec2(ui.available_width().min(560.0), crate::note_audio::HEIGHT);
            let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
            let has = d.cues.iter().any(|c| c.src == src);
            let audio = &mut d.audio.borrow_mut();
            let act = crate::note_audio::player(audio, ui, t, r.id, &path, rect, has, d.writable);
            if let Some(act) = act {
                *d.asked.borrow_mut() = Some((src.to_string(), path, act));
            }
            return;
        }
        ui.colored_label(t.dim_text, format!("🔊 {src}"));
    }

    /// Does what was clicked.
    fn finish(&self, app: &mut App, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        let _ = (app, ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let d = &self.desktop;
            app.note_audio = d.audio.take();
            if let Some((src, path, act)) = d.asked.take() {
                crate::note_audio::act(app, ctx, d.tab, &src, &path, act);
            }
            for c in d.cues.iter() {
                if app.markdown.cache.remove_link_hook(&c.url) == Some(true) {
                    crate::note_audio::play_link(app, ctx, d.index, &c.url);
                }
            }
        }
    }
}

/// The language of the block a recording is made for the viewer.
const SOUND: &str = "nex-recording";

/// `text` with every line that is a recording and nothing else as a block of
/// code, which can be drawn as a player; and those lines, each with the
/// number of its block among all that begin like it (the text can have some
/// of its own).
fn with_players(text: &str) -> (String, Vec<(usize, String)>) {
    let start = format!("```{SOUND}\n");
    let mut out = String::with_capacity(text.len());
    let (mut sounds, mut fence) = (Vec::new(), None::<String>);
    let mut alike = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        // (not in code)
        let mark: String = t.chars().take_while(|c| *c == '`' || *c == '~').collect();
        match &fence {
            Some(open) if mark.starts_with(open.as_str()) && mark == t => fence = None,
            None if mark.len() >= 3 => fence = Some(mark),
            _ => {}
        }
        let sound = (fence.is_none() && line.starts_with('!') && !t.contains('`'))
            .then(|| crate::live_images::images_of(t))
            .filter(|i| i.len() == 1 && crate::live_images::only_picture(t))
            .and_then(|i| i.into_iter().next())
            .filter(|s| crate::live_images::is_sound(s));
        match sound {
            Some(src) => {
                let end = &line[line.trim_end_matches(['\r', '\n']).len()..];
                let written = line.trim_end_matches(['\r', '\n']);
                out.push_str(&format!("```{SOUND}\n{src}\n```{end}"));
                sounds.push((alike, written.to_string()));
                alike += 1;
            }
            None => {
                alike += usize::from(line == start);
                out.push_str(line);
            }
        }
    }
    (out, sounds)
}

/// The text [`with_players`] was given, whatever was ticked in it since.
fn without_players(text: &str, sounds: &[(usize, String)]) -> String {
    let start = format!("```{SOUND}\n");
    let mut sounds = sounds.iter().peekable();
    let mut alike = 0;
    let mut out = String::with_capacity(text.len());
    let mut lines = text.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let number = alike;
        alike += usize::from(line == start);
        let ours = sounds.next_if(|(n, _)| line == start && *n == number);
        let Some((_, written)) = ours else {
            out.push_str(line);
            continue;
        };
        out.push_str(written);
        let _ = lines.next();
        let end = lines.next().unwrap_or_default();
        out.push_str(end.trim_start_matches('`'));
    }
    out
}

/// A `.base` file: its views of the notes (crate::note_query).
fn base_ui(app: &mut App, ui: &mut Ui, index: usize) {
    crate::md_images::install(ui.ctx());
    let text = app.tabs[index].doc.text();
    let queries = crate::note_query::ui::Blocks::new(app, index);
    egui::ScrollArea::vertical()
        .id_salt(("base_preview", app.tabs[index].id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| queries.show(ui, "base", &text));
        });
    let ctx = ui.ctx().clone();
    queries.finish(app, &ctx);
}

/// An HTML block: its `<img>` pictures (README logos and badges), or the
/// HTML as it is written when it has none.
pub fn html_block(ui: &mut Ui, html: &str, base: &str) {
    let images = crate::md_images::html_images(html);
    if images.is_empty() {
        ui.label(
            egui::RichText::new(html.trim_end())
                .monospace()
                .color(ui.visuals().weak_text_color()),
        );
        return;
    }
    let centered = html.to_ascii_lowercase().contains("center");
    // centered: the row's width from the last frame, half the rest before it
    let id = ui.scope_id().with(("md_html_row", html));
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    ui.horizontal_wrapped(|ui| {
        let max = ui.available_width();
        let start = ui.cursor().left();
        if centered && last > 0.0 && last < max {
            ui.add_space((max - last) / 2.0);
        }
        let mut right = start;
        for (src, width, alt) in images {
            let uri = crate::md_images::resolve(&src, base);
            let mut image = egui::Image::from_uri(uri).max_width(max);
            image = match width {
                Some(w) => image.fit_to_exact_size(egui::vec2(w.min(max), f32::INFINITY)),
                None => image.fit_to_original_size(1.0),
            };
            let resp = ui.add(image);
            right = right.max(resp.rect.right());
            if !alt.is_empty() {
                resp.on_hover_text(alt);
            }
        }
        let width = right
            - start
            - if centered && last > 0.0 && last < max {
                (max - last) / 2.0
            } else {
                0.0
            };
        if (width - last).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, width));
            ui.ctx().request_repaint();
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn recordings_are_blocks_and_back() {
        let text = "a\r\n![Rec 1](a%20b.ogg)\r\n\r\n- [ ] x\n```\n![](c.ogg)\n```\n![[d.mp3]]";
        let (with, sounds) = super::with_players(text);
        assert_eq!(sounds.len(), 2);
        assert!(with.contains("```nex-recording\na%20b.ogg\n```\r\n"));
        assert!(with.contains("```\n![](c.ogg)\n```"));
        assert_eq!(super::without_players(&with, &sounds), text);
        let ticked = with.replace("[ ]", "[x]");
        assert_eq!(
            super::without_players(&ticked, &sounds),
            text.replace("[ ]", "[x]")
        );
        assert_eq!(super::with_players("a ![](b.ogg) c").0, "a ![](b.ogg) c");
    }

    #[test]
    fn html_for_the_clipboard() {
        let html =
            super::to_html("# A & B\n\nSome **strong** [link](https://example.com/).\n\n- One\n");
        for part in [
            "<h1",
            "A &amp; B",
            "<strong>strong</strong>",
            "href=\"https://example.com/\"",
            "<li>",
        ] {
            assert!(html.contains(part), "{part}: {html}");
        }
        // the properties are copied as they are shown
        let html = super::to_html("---\ntitle: A & B\ntags: [x, y]\n---\nBody\n");
        let table = "<table><tr><td>title</td><td>A &amp; B</td></tr>\
                     <tr><td>tags</td><td>x, y</td></tr></table>";
        assert!(html.starts_with(table) && html.contains("Body"), "{html}");
        // so deep that a small stack would end the program
        let deep = format!("{}end", "> ".repeat(3000));
        assert!(super::to_html(&deep).contains("end"));
    }

    #[test]
    fn html_becomes_markdown() {
        // as Google Docs puts it on the clipboard: all of it in a <b> that
        // is not bold
        let docs = "<meta charset='utf-8'><b style=\"font-weight:normal;\" id=\"docs-internal-guid-1\">\
            <h2 dir=\"ltr\"><span style=\"font-weight:400\">Head</span></h2>\
            <p dir=\"ltr\"><span style=\"font-weight:400\">A </span>\
            <span style=\"font-weight:700\">bold</span><span style=\"font-weight:400\"> word</span></p></b>";
        assert!(super::looks_like_html(docs));
        assert_eq!(super::from_html(docs), "## Head\n\nA **bold** word");
        // a title block is text, not only what a file says of itself
        let title = "<div><h1 class=\"title\">Keep me</h1><p class=\"author\">A</p></div>";
        assert_eq!(super::from_html(title), "# Keep me\n\nA");
        let beside = "<div><h1 class=\"title\">Report</h1>Keep this.</div>";
        assert_eq!(super::from_html(beside), "# Report\n\nKeep this.");
        let page = "<html><head><title>Tab</title></head><body><p>x</p></body></html>";
        assert_eq!(super::from_html(page), "x");
        // a part of a line stays one, and what is around it
        assert_eq!(super::from_html("<b>two</b>"), "**two**");
        assert_eq!(super::from_html(" <p>x</p>\n\n"), " x\n\n");
        for html in [
            "<!-- a --> <p>x</p>",
            "<!DOCTYPE HTML>",
            "<br/>",
            "<P class='a'>x",
        ] {
            assert!(super::looks_like_html(html), "{html}");
        }
        for other in [
            "<p:item xmlns:p=\"urn:test\">keep</p:item>",
            "<a-b>x</a-b>",
            "<!-- never closed <p>x</p>",
            "plain",
            "a < b",
            "<note><to>x</to></note>",
            "<?xml version=\"1.0\"?><p/>",
        ] {
            assert!(!super::looks_like_html(other), "{other}");
        }
    }

    /// (The library's own tests are not run here.)
    #[test]
    fn web_addresses_in_text() {
        let found = |text: &str| -> Vec<String> {
            let pieces = egui_commonmark::addresses(text);
            assert_eq!(pieces.iter().map(|p| p.0).collect::<String>(), text);
            let links = pieces.iter().filter(|p| p.1);
            links.map(|p| p.0.to_string()).collect()
        };
        assert_eq!(
            found("é (https://a.b/c_(d)), http://x.y/ñ. xhttp://no"),
            ["https://a.b/c_(d)", "http://x.y/ñ"]
        );
        assert!(found("https:// http http:// é").is_empty());
        // a long end is read once
        let began = std::time::Instant::now();
        let long = format!("http://a.b{}", ".)".repeat(100_000));
        assert_eq!(found(&long), ["http://a.b"]);
        assert!(began.elapsed().as_secs() < 5);
    }

    #[test]
    fn renders_without_panic() {
        let ctx = egui::Context::default();
        let mut cache = egui_commonmark::CommonMarkCache::default();
        let mut text =
            "# Title\n\n- [ ] task\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn x() {}\n```\n"
                .to_string();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            egui_commonmark::CommonMarkViewer::new().show_mut(ui, &mut cache, &mut text);
        });
        out.textures_delta.clear();
    }
}
