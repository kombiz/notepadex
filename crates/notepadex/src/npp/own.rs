//! Scintilla windows that plugins make for themselves: AnalysePlugin's
//! results, Python Script's console. NotepadEX draws the two editors
//! itself, but these are windows in a plugin's panel, so they paint
//! themselves: the text in the colours of the default style, a scroll bar,
//! and clicks. A plugin's styles are not kept, so there is one colour.

use super::msgs::*;
use super::win::{window_of, with_app, ScNotification};
use crate::app::App;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::SetScrollInfo;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The number of the first of these views: 0 and 1 are the user's.
pub const FIRST: usize = 2;
/// Pixels left of the text.
const MARGIN: i32 = 4;

/// Text and background of the default style, 0xBBGGRR.
fn colours(app: &App, view: usize) -> [u32; 2] {
    let extra = &app.npp.extra[view - FIRST].1;
    [(false, extra.default_fore), (true, extra.default_back)].map(|(back, default)| {
        *extra
            .style_colours
            .get(&(STYLE_DEFAULT, back))
            .unwrap_or(&default)
    })
}

/// Runs a message for view `view`, and has its window painted again if the
/// message changed what it shows.
pub fn watch(app: &mut App, view: usize, f: impl FnOnce(&mut App) -> isize) -> isize {
    if view < FIRST || view - FIRST >= app.npp.extra.len() {
        return f(app);
    }
    let look = |app: &App| {
        let tab = &app.npp.extra[view - FIRST].0;
        (
            tab.doc.revision(),
            tab.view.scroll_to_line,
            colours(app, view),
        )
    };
    let before = look(app);
    let r = f(app);
    if before != look(app) {
        if let Some(hwnd) = window_of(view) {
            // SAFETY: a window of this program.
            unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
        }
    }
    r
}

/// What to paint.
struct Page {
    lines: Vec<Vec<u16>>,
    top: usize,
    total: usize,
    colours: [u32; 2],
}

/// The page of `rows` lines that view `view` shows, with chars of `cell`
/// pixels.
fn page(app: &mut App, view: usize, rows: usize, cell: (i32, i32)) -> Page {
    let colours = colours(app, view);
    let (tab, extra) = &mut app.npp.extra[view - FIRST];
    (extra.char_width, extra.line_height) = cell;
    let total = tab.doc.len_lines();
    let top = tab
        .view
        .scroll_to_line
        .take()
        .unwrap_or(tab.view.visible_lines.0)
        .min(total.saturating_sub(rows));
    tab.view.visible_lines = (top, (top + rows).min(total));
    let width = extra.tab_width.max(1);
    let lines = (top..(top + rows + 1).min(total))
        .map(|line| {
            let mut text = String::new();
            // no window is wider than this
            for c in tab.doc.line_text(line).chars().take(4000) {
                match c {
                    '\t' => {
                        let n = text.chars().count();
                        text.extend(std::iter::repeat_n(' ', width - n % width));
                    }
                    '\r' | '\n' => {}
                    c => text.push(c),
                }
            }
            text.encode_utf16().collect()
        })
        .collect();
    Page {
        lines,
        top,
        total,
        colours,
    }
}

unsafe fn paint(hwnd: HWND, view: usize) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut look: LOGFONTW = std::mem::zeroed();
    look.lfHeight = -(10 * GetDeviceCaps(dc, LOGPIXELSY as i32) / 72);
    for (to, from) in look.lfFaceName.iter_mut().zip("Consolas".encode_utf16()) {
        *to = from;
    }
    let font = CreateFontIndirectW(&look);
    let old = SelectObject(dc, font);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(dc, &mut tm);
    let cell = (tm.tmAveCharWidth.max(1), tm.tmHeight.max(1));
    let mut all: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut all);
    let rows = (all.bottom / cell.1).max(1) as usize;
    let page = with_app(|app| page(app, view, rows, cell));
    if let Some(page) = &page {
        SetTextColor(dc, page.colours[0]);
        SetBkColor(dc, page.colours[1]);
        // every row is filled, those after the text too
        for row in 0..=rows {
            let y = row as i32 * cell.1;
            let r = RECT {
                top: y,
                bottom: y + cell.1,
                ..all
            };
            let text = page.lines.get(row).map_or(&[][..], |l| l);
            ExtTextOutW(
                dc,
                MARGIN,
                y,
                ETO_OPAQUE,
                &r,
                text.as_ptr(),
                text.len() as u32,
                std::ptr::null(),
            );
        }
    }
    SelectObject(dc, old);
    DeleteObject(font);
    EndPaint(hwnd, &ps);
    if let Some(page) = page {
        let mut info: SCROLLINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
        info.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
        info.nMax = page.total.saturating_sub(1) as i32;
        info.nPage = rows as u32;
        info.nPos = page.top as i32;
        SetScrollInfo(hwnd, SB_VERT, &info, 1);
    }
}

/// Scrolls: `to` gives the first line from the one now and the lines of a
/// page.
unsafe fn scroll(hwnd: HWND, view: usize, to: impl FnOnce(isize, isize) -> isize) {
    with_app(|app| {
        let view = &mut app.npp.extra[view - FIRST].0.view;
        let (top, end) = view.visible_lines;
        let to = to(top as isize, end.saturating_sub(top) as isize);
        view.scroll_to_line = Some(to.max(0) as usize);
    });
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

/// Puts the caret where the mouse is.
fn click(app: &mut App, view: usize, l: LPARAM) {
    let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
    let (tab, extra) = &mut app.npp.extra[view - FIRST];
    let row = (y / extra.line_height.max(1)).max(0) as usize;
    let line = (tab.view.visible_lines.0 + row).min(tab.doc.len_lines().saturating_sub(1));
    let col = ((x - MARGIN) / extra.char_width.max(1)).max(0) as usize;
    let text = tab.doc.line_text(line);
    let len = text.trim_end_matches(['\r', '\n']).chars().count();
    let pos = tab.doc.line_start(line) + col.min(len);
    tab.doc.set_caret(pos, false);
}

/// Answers what Windows sends to the window of view `view`; `None` for what
/// does not matter here.
///
/// # Safety
/// A message of `hwnd`, the window of that view.
pub unsafe fn window(hwnd: HWND, view: usize, msg: u32, w: WPARAM, l: LPARAM) -> Option<isize> {
    match msg {
        WM_PAINT => paint(hwnd, view),
        // painting fills all of it
        WM_ERASEBKGND => return Some(1),
        WM_SIZE => {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        WM_MOUSEWHEEL => {
            let lines = (w >> 16) as i16 as isize * 3 / WHEEL_DELTA as isize;
            scroll(hwnd, view, |top, _| top - lines);
        }
        WM_VSCROLL => {
            let mut info: SCROLLINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
            info.fMask = SIF_TRACKPOS;
            GetScrollInfo(hwnd, SB_VERT, &mut info);
            scroll(hwnd, view, |top, rows| match (w & 0xFFFF) as i32 {
                SB_LINEUP => top - 1,
                SB_LINEDOWN => top + 1,
                SB_PAGEUP => top - rows,
                SB_PAGEDOWN => top + rows,
                SB_THUMBTRACK | SB_THUMBPOSITION => info.nTrackPos as isize,
                SB_TOP => 0,
                SB_BOTTOM => i32::MAX as isize,
                _ => top,
            });
        }
        WM_LBUTTONDOWN => {
            SetFocus(hwnd);
            with_app(|app| click(app, view, l));
        }
        // AnalysePlugin goes to the line of the result
        WM_LBUTTONDBLCLK => {
            with_app(|app| click(app, view, l));
            let id = GetDlgCtrlID(hwnd) as usize;
            let mut n = ScNotification::new(hwnd, id, SCN_DOUBLECLICK);
            n.position = SendMessageW(hwnd, SCI_GETCURRENTPOS, 0, 0);
            n.line = SendMessageW(hwnd, SCI_LINEFROMPOSITION, n.position as usize, 0);
            SendMessageW(
                GetParent(hwnd),
                WM_NOTIFY,
                id,
                &mut n as *mut ScNotification as isize,
            );
        }
        _ => return None,
    }
    Some(0)
}
