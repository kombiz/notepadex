//! Edit > Auto-Completion without a language server: Function Completion
//! (the language's functions and keywords), Word Completion (the words of the
//! document), Path Completion, and the Function Parameters Hint with its
//! previous/next signature. Preferences > Auto-Completion decides what
//! opens on its own while typing.

use crate::app::App;
use crate::lsp::is_word_char;
use crate::lsp_ui::{CallTip, CompletionEntry, CompletionList};
use crate::resources::cmd::*;
use nex_core::Document;
use std::rc::Rc;

/// Where the entries of the list come from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Source {
    /// The functions and keywords of the language (Notepad++'s function
    /// completion).
    #[default]
    Keywords,
    Words,
    Both,
    Path,
}

#[derive(Debug, Default)]
pub struct AutoComplete {
    pub source: Source,
    /// The document's revision and the caret the list is of.
    at: (u64, usize),
    /// What [`functions`] found for a language, by its name.
    functions: Option<(&'static str, Rc<Functions>)>,
}

/// An entry of the list, and whether it is a function.
type Entry = (String, bool);

/// The functions and keywords of a language.
#[derive(Debug, Default)]
struct Functions {
    /// Whether `PRI` finds `print`.
    ignore_case: bool,
    /// What names have besides letters, digits and `_`: the `.` of
    /// `math.sqrt`.
    name_chars: String,
    /// By [`Functions::key`] of their names, in this order.
    entries: Vec<(String, Entry)>,
}

impl Functions {
    /// Names with the same key are the same one.
    fn key(&self, name: &str) -> String {
        match self.ignore_case {
            // (letter by letter, or a word would end other than its start)
            true => name.chars().flat_map(char::to_lowercase).collect(),
            false => name.to_string(),
        }
    }

    fn add(&mut self, name: &str, function: bool) {
        let entry = (name.to_string(), function);
        self.entries.push((self.key(name), entry));
    }

    fn starting(&self, prefix: &str) -> impl Iterator<Item = &Entry> {
        let key = self.key(prefix);
        let from = self.entries.partition_point(|(name, _)| *name < key);
        let found = self.entries[from..].iter();
        found
            .take_while(move |(name, _)| name.starts_with(&key))
            .map(|(_, entry)| entry)
    }
}

const PAGE: &str = "Auto-Completion";
const MAX_ENTRIES: usize = 500;

/// The name of Notepad++'s autoCompletion/<name>.xml for a language.
fn api_name(language: &str) -> &str {
    match language {
        "javascript.js" => "javascript",
        "coffeescript" => "coffee",
        "latex" => "tex",
        other => other.strip_prefix("udl:").unwrap_or(other),
    }
}

/// The API file built in, with its name.
fn built_in(language: &str) -> Option<&'static (&'static str, &'static [u8])> {
    let file = format!("{}.xml", api_name(language));
    let mut all = crate::resources::AUTO_COMPLETIONS.iter();
    all.find(|(f, _)| !language.starts_with("udl:") && f.eq_ignore_ascii_case(&file))
}

/// The API file of a language: the user's, from the `autoCompletion` folder
/// of the settings, else the one built in.
fn api_file(language: &str) -> Option<String> {
    let built_in = built_in(language);
    // (a user defined language can have any name)
    #[cfg(not(target_arch = "wasm32"))]
    if !api_name(language).contains(['/', '\\', ':']) {
        let folder = crate::app::config_dir().join("autoCompletion");
        let file = format!("{}.xml", api_name(language));
        let names = [Some(file.as_str()), built_in.map(|(f, _)| *f)];
        let mut texts = (names.into_iter().flatten())
            .filter_map(|name| std::fs::read_to_string(folder.join(name)).ok());
        if let Some(text) = texts.next() {
            return Some(text);
        }
    }
    unpacked(built_in?.1)
}

fn unpacked(api: &[u8]) -> Option<String> {
    String::from_utf8(miniz_oxide::inflate::decompress_to_vec(api).ok()?).ok()
}

fn parse_api(xml: &str) -> Option<Functions> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).ok()?;
    let all = doc.descendants();
    let api = { all }.find(|n| n.has_tag_name("AutoComplete"))?;
    let environment = api.children().find(|n| n.has_tag_name("Environment"));
    let set = |name: &str| environment.and_then(|e| e.attribute(name));
    let mut found = Functions {
        ignore_case: set("ignoreCase") != Some("no"),
        name_chars: set("additionalWordChar").unwrap_or_default().to_string(),
        entries: Vec::new(),
    };
    for word in api.children().filter(|n| n.has_tag_name("KeyWord")) {
        if let Some(name) = word.attribute("name").filter(|n| !n.is_empty()) {
            found.add(name, word.attribute("func") == Some("yes"));
        }
    }
    Some(found)
}

/// The functions and keywords of the active document's language: those of
/// its API file, and the keywords it is highlighted with.
fn functions(app: &mut App) -> Rc<Functions> {
    let index = app.active.min(app.tabs.len() - 1);
    let language = crate::lsp::language_of(app, index).name;
    if let Some((name, functions)) = &app.autocomplete.functions {
        if *name == language {
            return functions.clone();
        }
    }
    let api = api_file(language).and_then(|xml| parse_api(&xml));
    let mut found = api.unwrap_or(Functions {
        ignore_case: true,
        ..Default::default()
    });
    if let Some((_, lists)) = crate::styler::language_model(language) {
        for word in lists.iter().flat_map(|(_, words)| words.split_whitespace()) {
            found.add(word, false);
        }
    }
    // the functions first, then the API file's spelling
    (found.entries).sort_by(|(a, x), (b, y)| (a, !x.1).cmp(&(b, !y.1)));
    (found.entries).dedup_by(|(b, _), (a, _)| a == b);
    let found = Rc::new(found);
    app.autocomplete.functions = Some((language, found.clone()));
    found
}

/// The words of `doc` that start with `prefix` (and are longer).
pub fn words(doc: &Document, prefix: &str, ignore_numbers: bool) -> Vec<String> {
    let text = doc.text();
    let mut found: std::collections::HashSet<&str> = Default::default();
    let wanted = |word: &str| {
        word.len() > prefix.len() && !(ignore_numbers && word.chars().all(|c| c.is_ascii_digit()))
    };
    let end_of = |from: usize| {
        let rest = text[from..].char_indices();
        rest.skip_while(|(_, c)| is_word_char(*c))
            .map(|(i, _)| from + i)
            .next()
            .unwrap_or(text.len())
    };
    // where the prefix is, most of a long text is passed over at once
    let mut from = 0;
    while let Some(i) = memchr::memmem::find(&text.as_bytes()[from..], prefix.as_bytes()) {
        let at = from + i;
        let end = end_of(at + prefix.len());
        let starts = text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word_char(c));
        if starts && wanted(&text[at..end]) {
            found.insert(&text[at..end]);
        }
        // (the rest of the word starts no other one)
        let step = text[at..].chars().next().map_or(1, char::len_utf8);
        from = end.max(at + step);
        if from >= text.len() {
            break;
        }
    }
    let mut out: Vec<String> = found.into_iter().map(String::from).collect();
    out.sort();
    out.truncate(MAX_ENTRIES);
    out
}

/// The text before `caret` that may be a path: back to a space, quote or
/// bracket. Returns the start of the name being typed and the directory.
fn path_before(doc: &Document, caret: usize) -> Option<(usize, String, String)> {
    let line_start = doc.line_start(doc.line_of(caret));
    let before = doc.slice(line_start, caret);
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace() || "\"'<>|(),;=".contains(*c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let candidate = &before[start..];
    let sep = candidate.rfind(['/', '\\'])?;
    let dir = candidate[..=sep].to_string();
    let partial = candidate[sep + 1..].to_string();
    let name_start = caret - partial.chars().count();
    Some((name_start, dir, partial))
}

#[cfg(not(target_arch = "wasm32"))]
fn path_entries(doc: &Document, dir: &str, partial: &str) -> Vec<String> {
    let mut path = std::path::PathBuf::from(dir);
    if path.is_relative() {
        if let Some(base) = doc.path.as_ref().and_then(|p| p.parent()) {
            path = base.join(path);
        }
    }
    let lower = partial.to_lowercase();
    let mut out: Vec<String> = std::fs::read_dir(&path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.to_lowercase().starts_with(&lower))
        .collect();
    out.sort_by_key(|n| n.to_lowercase());
    out
}

#[cfg(target_arch = "wasm32")]
fn path_entries(_doc: &Document, _dir: &str, _partial: &str) -> Vec<String> {
    Vec::new()
}

/// Where what `source` completes starts: the word before the caret, with
/// what is before a `.` when the language has such a function.
fn start_of(app: &mut App, source: Source) -> Option<usize> {
    let index = app.active.min(app.tabs.len() - 1);
    let caret = app.tabs[index].doc.sel.caret;
    if source == Source::Path {
        return path_before(&app.tabs[index].doc, caret).map(|(start, _, _)| start);
    }
    let word = crate::lsp::word_start(&app.tabs[index].doc, caret);
    if source == Source::Words {
        return Some(word);
    }
    let functions = functions(app);
    let doc = &app.tabs[index].doc;
    let line = doc.slice(doc.line_start(doc.line_of(caret)), caret);
    let in_name = |c: &char| is_word_char(*c) || functions.name_chars.contains(*c);
    let name = caret - line.chars().rev().take_while(in_name).count();
    let known = name < word && functions.starting(&doc.slice(name, caret)).next().is_some();
    Some(if known { name } else { word })
}

/// The entries of `source` for the word before the caret, and its start.
fn entries(app: &mut App, source: Source) -> (usize, Vec<Entry>) {
    let index = app.active.min(app.tabs.len() - 1);
    let caret = app.tabs[index].doc.sel.caret;
    let start = start_of(app, source);
    let functions = match source {
        Source::Keywords | Source::Both => Some(functions(app)),
        Source::Words | Source::Path => None,
    };
    let doc = &app.tabs[index].doc;
    let page = app.dialogs.preference_page(PAGE);
    let ignore_numbers = page.checked("IDD_AUTOC_IGNORENUMBERS");
    let plain = |names: Vec<String>| names.into_iter().map(|n| (n, false));
    if source == Source::Path {
        return match path_before(doc, caret) {
            Some((start, dir, partial)) => {
                (start, plain(path_entries(doc, &dir, &partial)).collect())
            }
            None => (caret, Vec::new()),
        };
    }
    let start = start.unwrap_or(caret);
    let prefix = doc.slice(start, caret);
    let mut list: Vec<Entry> = Vec::new();
    if let Some(functions) = functions {
        let found = functions.starting(&prefix).filter(|(n, _)| *n != prefix);
        list.extend(found.take(MAX_ENTRIES).cloned());
    }
    if matches!(source, Source::Words | Source::Both) {
        if start == crate::lsp::word_start(doc, caret) {
            list.extend(plain(words(doc, &prefix, ignore_numbers)));
        }
        list.sort_by_cached_key(|(name, function)| (name.to_lowercase(), name.clone(), !function));
        list.dedup_by(|b, a| a.0 == b.0);
        list.truncate(MAX_ENTRIES);
    }
    (start, list)
}

/// Shows the list of `source`. `insert_single`: one entry is inserted at
/// once (Word Completion does so). False when there was nothing to show.
fn show(app: &mut App, source: Source, insert_single: bool) -> bool {
    // (an entry chosen in this frame is of the list before)
    app.tab().view.lsp.accept = None;
    let (start, list) = entries(app, source);
    let tab = app.tab();
    if list.is_empty() {
        tab.view.lsp.completion = None;
        return false;
    }
    if insert_single && list.len() == 1 {
        let caret = tab.doc.sel.caret;
        tab.doc.replace_range(start, caret, &list[0].0);
        let to = start + list[0].0.chars().count();
        tab.doc.set_caret(to, false);
        tab.view.lsp.completion = None;
        return true;
    }
    let at = (tab.doc.revision(), tab.doc.sel.caret);
    app.autocomplete.source = source;
    app.autocomplete.at = at;
    let tab = app.tab();
    tab.view.lsp.completion = Some(CompletionList {
        entries: list
            .into_iter()
            .map(|(label, function)| CompletionEntry {
                label,
                detail: None,
                // CompletionItemKind.Function
                kind: function.then_some(3),
                styled: None,
                deprecated: false,
            })
            .collect(),
        selected: 0,
        word_start: start,
        local: true,
        doc: None,
    });
    tab.view.focus = true;
    true
}

/// What the editor asked of the list this frame: before the language
/// servers see it.
pub fn frame(app: &mut App) {
    if app.tabs.is_empty() {
        return;
    }
    let index = app.active.min(app.tabs.len() - 1);
    // Preferences > Performance > "Allow Auto-Completion" in a large file
    if crate::prefs::large_file(app, index).is_some_and(|l| !l.auto_completion) {
        return;
    }
    let tab_id = app.tabs[index].id;
    let mut local = (app.tabs[index].view.lsp.completion.as_ref()).is_some_and(|c| c.local);
    if local && !follows(app, index) {
        let view = &mut app.tabs[index].view.lsp;
        (view.completion, view.accept, local) = (None, None, false);
    }
    let page = app.dialogs.preference_page(PAGE);
    let hint_on_input = page.checked("IDD_FUNC_CHECK");
    let auto = page.checked("IDD_AUTOC_ENABLECHECK");
    let from = page
        .sliders
        .get("IDC_AUTOC_CHAR_SLIDER")
        .copied()
        .unwrap_or(1.0)
        .max(1.0) as usize;
    let source = match page
        .texts
        .get("radio:IDD_AUTOC_FUNCRADIO")
        .map(String::as_str)
    {
        Some("IDD_AUTOC_WORDRADIO") => Source::Words,
        Some("IDD_AUTOC_FUNCRADIO") => Source::Keywords,
        _ => Source::Both,
    };
    let typed = app.tabs[index].view.lsp.typed;
    // the call tip follows the caret
    if let Some(tip) = &app.tabs[index].view.lsp.calltip {
        let doc = &app.tabs[index].doc;
        if doc.sel.caret <= tip.open || typed == Some(')') {
            app.tabs[index].view.lsp.calltip = None;
        }
    }
    if hint_on_input && typed == Some('(') {
        calltip(app);
    }
    let index = app.active.min(app.tabs.len() - 1);
    if local {
        let view = &mut app.tabs[index].view.lsp;
        if let Some(i) = view.accept.take() {
            accept(app, i);
            return;
        }
        if let Some(c) = view.typed.take() {
            let src = app.autocomplete.source;
            // the `.` of a name such as `math.sqrt`
            let caret = app.tabs[index].doc.sel.caret;
            let named = matches!(src, Source::Keywords | Source::Both)
                && start_of(app, src).is_some_and(|start| start < caret);
            if is_word_char(c) || named || (src == Source::Path && c != ' ') {
                show(app, src, false);
            } else {
                app.tabs[index].view.lsp.completion = None;
            }
        }
        return;
    }
    // on each input, when no language server completes
    if let Some(c) = typed {
        if auto && is_word_char(c) && !crate::lsp::server_running(app, tab_id) {
            let doc = &app.tabs[index].doc;
            let caret = doc.sel.caret;
            let typed_len = caret - crate::lsp::word_start(doc, caret);
            if typed_len >= from {
                show(app, source, false);
            }
        }
    }
}

/// Whether the list on screen still is of the word before the caret. It is
/// made again when the caret or the text changed, and no entry of the old
/// one is taken.
fn follows(app: &mut App, index: usize) -> bool {
    let tab = &mut app.tabs[index];
    let (doc, view) = (&tab.doc, &mut tab.view.lsp);
    if (doc.revision(), doc.sel.caret) == app.autocomplete.at && doc.sel.is_empty() {
        return true;
    }
    view.accept = None;
    // (a typed letter makes a new list)
    if view.typed.is_some() {
        return true;
    }
    let of = view.completion.as_ref().map(|list| list.word_start);
    let (caret, selects) = (doc.sel.caret, !doc.sel.is_empty());
    let source = app.autocomplete.source;
    let start = start_of(app, source);
    let gone = source != Source::Path && start == Some(caret);
    !selects && !gone && start == of && show(app, source, false)
}

fn accept(app: &mut App, i: usize) {
    let tab = app.tab();
    let Some(list) = tab.view.lsp.completion.take() else {
        return;
    };
    let Some(entry) = list.entries.get(i) else {
        return;
    };
    let caret = tab.doc.sel.caret;
    let start = list.word_start.min(caret);
    tab.doc.replace_range(start, caret, &entry.label);
    let to = start + entry.label.chars().count();
    tab.doc.set_caret(to, false);
    tab.view.reveal_caret = true;
}

// ----- Function Parameters Hint --------------------------------------------------

/// The `(` of the call the caret is in, and the function's name.
fn call_at(doc: &Document, caret: usize) -> Option<(usize, String)> {
    let from = caret.saturating_sub(2000);
    let before: Vec<char> = doc.slice(from, caret).chars().collect();
    let mut depth = 0;
    let mut i = before.len();
    while i > 0 {
        i -= 1;
        match before[i] {
            ')' => depth += 1,
            '(' if depth > 0 => depth -= 1,
            '(' => {
                let mut j = i;
                while j > 0 && before[j - 1] == ' ' {
                    j -= 1;
                }
                let end = j;
                while j > 0 && is_word_char(before[j - 1]) {
                    j -= 1;
                }
                if j == end {
                    return None;
                }
                let name: String = before[j..end].iter().collect();
                return Some((from + i, name));
            }
            ';' | '{' | '}' if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// Signatures of function `name` defined in `text`: `name(...)` after a
/// definition keyword or a type, its parameters up to the matching `)`.
pub fn signatures(text: &str, name: &str) -> Vec<String> {
    const DEFINE: [&str; 8] = [
        "fn", "def", "function", "func", "sub", "proc", "void", "static",
    ];
    let mut out = Vec::new();
    let mut search = 0;
    while let Some(found) = text[search..].find(name) {
        let at = search + found;
        search = at + name.len();
        let before = &text[..at];
        if before.chars().next_back().is_some_and(is_word_char) {
            continue;
        }
        let after = text[at + name.len()..].trim_start_matches(' ');
        if !after.starts_with('(') {
            continue;
        }
        // what comes before the name on its line: a keyword or a type
        let line = before.rsplit('\n').next().unwrap_or("").trim();
        let last = line.split_whitespace().last().unwrap_or("");
        let defines = DEFINE.contains(&last)
            || (!line.is_empty()
                && last
                    .chars()
                    .all(|c| is_word_char(c) || "*&<>:,[]".contains(c))
                && !matches!(
                    last,
                    "return" | "new" | "else" | "await" | "yield" | "throw" | "case"
                )
                && !line.ends_with('=')
                && !line.contains('('));
        if !defines {
            continue;
        }
        let open = text.len() - after.len();
        let mut depth = 0;
        let mut end = None;
        for (k, c) in text[open..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(open + k + 1);
                        break;
                    }
                }
                _ => {}
            }
            if k > 600 {
                break;
            }
        }
        let Some(end) = end else {
            continue;
        };
        let sig: String = format!("{name}{}", &text[open..end])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !out.contains(&sig) {
            out.push(sig);
        }
    }
    out
}

/// Edit > Auto-Completion > Function Parameters Hint.
fn calltip(app: &mut App) {
    let tab = app.tab();
    let caret = tab.doc.sel.caret;
    let Some((open, name)) = call_at(&tab.doc, caret) else {
        tab.view.lsp.calltip = None;
        return;
    };
    let signatures = signatures(&tab.doc.text(), &name);
    tab.view.lsp.calltip = (!signatures.is_empty()).then_some(CallTip {
        open,
        signatures,
        current: 0,
        param: None,
    });
}

/// The Auto-Completion commands. False for any other command.
pub fn run(app: &mut App, id: i32) -> bool {
    match id {
        IDM_EDIT_AUTOCOMPLETE => {
            // the language's functions, or the words when it has none
            if !show(app, Source::Keywords, false) {
                show(app, Source::Words, false);
            }
        }
        IDM_EDIT_AUTOCOMPLETE_CURRENTFILE => {
            show(app, Source::Words, true);
        }
        IDM_EDIT_AUTOCOMPLETE_PATH => {
            show(app, Source::Path, false);
        }
        IDM_EDIT_FUNCCALLTIP => calltip(app),
        IDM_EDIT_FUNCCALLTIP_PREVIOUS | IDM_EDIT_FUNCCALLTIP_NEXT => {
            if let Some(tip) = app.tab().view.lsp.calltip.as_mut() {
                let n = tip.signatures.len();
                tip.current = if id == IDM_EDIT_FUNCCALLTIP_NEXT {
                    (tip.current + 1) % n
                } else {
                    (tip.current + n - 1) % n
                };
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_list() {
        let doc = Document::from_bytes(b"alpha alphabet beta alpha 123 al");
        assert_eq!(words(&doc, "al", false), ["alpha", "alphabet"]);
        assert!(!words(&doc, "", true).contains(&"123".to_string()));
    }

    #[test]
    fn functions_of_the_languages() {
        let api = |file: &str| {
            let (_, packed) = (crate::resources::AUTO_COMPLETIONS.iter())
                .find(|(f, _)| *f == file)
                .unwrap();
            let mut api = parse_api(&unpacked(packed).unwrap()).unwrap();
            assert!(!api.entries.is_empty(), "{file}");
            api.entries.sort();
            api
        };
        for (file, _) in crate::resources::AUTO_COMPLETIONS {
            api(file);
        }
        let find = |api: &Functions, prefix: &str| -> Vec<Entry> {
            api.starting(prefix).cloned().collect()
        };
        let python = api("python.xml");
        assert_eq!(find(&python, "abs"), [("abs".to_string(), true)]);
        assert_eq!(find(&python, "ABS"), []);
        assert_eq!(find(&api("php.xml"), "ARRAY_MAP").len(), 1);
        assert_eq!(api("lua.xml").name_chars, ".:");
        // languages with other names than their files
        for language in ["javascript.js", "coffeescript", "latex", "baanc"] {
            assert!(built_in(language).is_some(), "{language}");
        }
        for language in ["../python", "normal", "udl:python"] {
            assert!(built_in(language).is_none(), "{language}");
        }
        for ignore_case in [true, false] {
            let mut greek = Functions {
                ignore_case,
                ..Default::default()
            };
            greek.add("ΟΣΑ", true);
            assert_eq!(find(&greek, "ΟΣ").len(), 1, "{ignore_case}");
        }
    }

    #[test]
    fn signatures_of_definitions() {
        let text =
            "fn add(a: i32, b: i32) -> i32 {}\nlet x = add(1, 2);\nint add(int a,\n    int b);\n";
        assert_eq!(
            signatures(text, "add"),
            ["add(a: i32, b: i32)", "add(int a, int b)"]
        );
        let doc = Document::from_bytes(b"x = add(1, f(2), ");
        assert_eq!(call_at(&doc, doc.len_chars()), Some((7, "add".to_string())));
    }

    #[test]
    fn paths() {
        let doc = Document::from_bytes(b"open \"src/ma");
        let (start, dir, partial) = path_before(&doc, doc.len_chars()).unwrap();
        assert_eq!((start, dir.as_str(), partial.as_str()), (10, "src/", "ma"));
    }
}
