//! Menu bar, toolbar, scroll bars and status bar of the main window, in classic Windows style.

use crate::draw::{Canvas, Fonts, Rect, DARK, FACE, HILITE, LIGHT, LINE_H, SHADOW};
use crate::icons;
use std::sync::OnceLock;

/// Picks the interface language: Indonesian unless the locale is English, as in rcontrol.
pub fn tr(id: &'static str, en: &'static str) -> &'static str {
    static EN: OnceLock<bool> = OnceLock::new();
    let english = *EN.get_or_init(|| {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .is_some_and(|v| v.starts_with("en"))
    });
    if english { en } else { id }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    Open, Previous, Next, Exit,
    ZoomIn, ZoomOut, Actual, Fit, FullScreen, SlideShow, Toolbar, StatusBar,
    RotateLeft, RotateRight,
    About,
}

/// What the commands need to know to look enabled or checked.
#[derive(Clone, Copy, Default)]
pub struct State {
    pub image: bool,
    pub several: bool,
    pub fit: bool,
    pub actual: bool,
    pub slideshow: bool,
    pub toolbar: bool,
    pub status: bool,
}

impl State {
    pub fn enabled(&self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Previous | Cmd::Next | Cmd::SlideShow => self.several,
            Cmd::ZoomIn | Cmd::ZoomOut | Cmd::Actual | Cmd::Fit | Cmd::RotateLeft
            | Cmd::RotateRight => self.image,
            _ => true,
        }
    }

    fn checked(&self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Fit => self.fit,
            Cmd::Actual => self.actual,
            Cmd::SlideShow => self.slideshow,
            Cmd::Toolbar => self.toolbar,
            Cmd::StatusBar => self.status,
            _ => false,
        }
    }
}

/// Command, Indonesian and English label with `&` before the access key, and shortcut.
type Item = Option<(Cmd, &'static str, &'static str, &'static str)>;

const MENUS: [(&str, &str, &[Item]); 4] = [
    ("&Berkas", "&File", &[
        Some((Cmd::Open, "&Buka...", "&Open...", "Ctrl+O")),
        None,
        Some((Cmd::Previous, "Gambar &sebelumnya", "&Previous image", "Page Up")),
        Some((Cmd::Next, "Gambar b&erikutnya", "&Next image", "Page Down")),
        None,
        Some((Cmd::Exit, "&Keluar", "E&xit", "Q")),
    ]),
    ("&Tampilan", "&View", &[
        Some((Cmd::Toolbar, "Bilah &alat", "&Toolbar", "")),
        Some((Cmd::StatusBar, "Bilah &status", "&Status bar", "")),
        None,
        Some((Cmd::ZoomIn, "Per&besar", "Zoom &in", "+")),
        Some((Cmd::ZoomOut, "Per&kecil", "Zoom &out", "-")),
        Some((Cmd::Actual, "&Ukuran asli", "&Actual size", "1")),
        Some((Cmd::Fit, "&Paskan ke jendela", "&Fit to window", "F")),
        None,
        Some((Cmd::FullScreen, "&Layar penuh", "F&ull screen", "F11")),
        Some((Cmd::SlideShow, "&Tayangan slide", "S&lide show", "Space")),
    ]),
    ("&Gambar", "&Image", &[
        Some((Cmd::RotateLeft, "Putar ke k&iri", "Rotate &left", "L")),
        Some((Cmd::RotateRight, "Putar ke k&anan", "Rotate &right", "R")),
    ]),
    ("Ba&ntuan", "&Help", &[
        Some((Cmd::About, "&Tentang rpv...", "&About rpv...", "")),
    ]),
];

/// Toolbar buttons; `None` is a gap between groups.
const TOOLS: [Option<Cmd>; 13] = [
    Some(Cmd::Open), None,
    Some(Cmd::Previous), Some(Cmd::Next), None,
    Some(Cmd::ZoomIn), Some(Cmd::ZoomOut), Some(Cmd::Actual), Some(Cmd::Fit), None,
    Some(Cmd::RotateLeft), Some(Cmd::RotateRight), Some(Cmd::SlideShow),
];

/// Explanation shown in the status bar.
fn hint(cmd: Cmd) -> &'static str {
    match cmd {
        Cmd::Open => tr("Membuka gambar lain", "Opens another image"),
        Cmd::Previous => tr("Gambar sebelumnya dalam folder ini", "Previous image in this folder"),
        Cmd::Next => tr("Gambar berikutnya dalam folder ini", "Next image in this folder"),
        Cmd::Exit => tr("Menutup rpv", "Closes rpv"),
        Cmd::ZoomIn => tr("Memperbesar tampilan", "Enlarges the view"),
        Cmd::ZoomOut => tr("Memperkecil tampilan", "Shrinks the view"),
        Cmd::Actual => tr("Menampilkan ukuran asli (100%)", "Shows the actual size (100%)"),
        Cmd::Fit => tr("Memaskan gambar ke jendela", "Fits the image to the window"),
        Cmd::FullScreen => tr("Memakai seluruh layar; Esc untuk kembali", "Uses the whole screen; Esc returns"),
        Cmd::SlideShow => tr("Berganti gambar setiap 3 detik", "Changes the image every 3 seconds"),
        Cmd::Toolbar => tr("Menampilkan atau menyembunyikan bilah alat", "Shows or hides the toolbar"),
        Cmd::StatusBar => tr("Menampilkan atau menyembunyikan bilah status", "Shows or hides the status bar"),
        Cmd::RotateLeft => tr("Memutar 90 derajat ke kiri", "Rotates 90 degrees left"),
        Cmd::RotateRight => tr("Memutar 90 derajat ke kanan", "Rotates 90 degrees right"),
        Cmd::About => tr("Versi dan lisensi", "Version and license"),
    }
}

const MENU_H: i32 = 19;
const TOOL_H: i32 = 28;
const STATUS_H: i32 = 20;
const ITEM_H: i32 = 18;
const RULE_H: i32 = 8;
pub const BAR: i32 = 16;

/// Splits a label into its text and the character position of the access key.
fn label(text: &str) -> (String, Option<usize>) {
    (text.replacen('&', "", 1), text.chars().position(|c| c == '&'))
}

fn access_key(text: &str) -> Option<char> {
    let (plain, at) = label(text);
    plain.chars().nth(at?).map(|c| c.to_ascii_lowercase())
}

/// Text with its access key underlined.
fn draw_label(c: &mut Canvas, f: &mut Fonts, x: i32, y: i32, text: &str, color: u32) {
    let (plain, at) = label(text);
    f.text(c, x, y, &plain, color);
    if let Some(at) = at {
        let before: String = plain.chars().take(at).collect();
        let key: String = plain.chars().skip(at).take(1).collect();
        let (left, width) = (f.width(&before), f.width(&key));
        c.fill(Rect::new(x + left, y + 13, width, 1), color);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { Less, More, PageLess, PageMore, Thumb }

/// One scroll bar over `total` pixels of which `page` are visible from `pos`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ScrollBar {
    pub rect: Rect,
    pub vertical: bool,
    pub total: i32,
    pub page: i32,
    pub pos: i32,
}

impl ScrollBar {
    fn length(&self) -> i32 {
        if self.vertical { self.rect.h } else { self.rect.w }
    }

    fn track(&self) -> i32 {
        (self.length() - 2 * BAR).max(0)
    }

    /// Start, measured from the start of the bar, and length of the thumb.
    fn thumb(&self) -> (i32, i32) {
        let track = self.track();
        let len = (i64::from(track) * i64::from(self.page) / i64::from(self.total.max(1))) as i32;
        let len = len.max(8).min(track);
        let range = i64::from((self.total - self.page).max(1));
        (BAR + (i64::from(track - len) * i64::from(self.pos) / range) as i32, len)
    }

    fn along(&self, x: i32, y: i32) -> i32 {
        if self.vertical { y - self.rect.y } else { x - self.rect.x }
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if !self.rect.contains(x, y) {
            return None;
        }
        let at = self.along(x, y);
        let (start, len) = self.thumb();
        Some(match at {
            _ if at < BAR => Part::Less,
            _ if at >= self.length() - BAR => Part::More,
            _ if at < start => Part::PageLess,
            _ if at >= start + len => Part::PageMore,
            _ => Part::Thumb,
        })
    }

    /// Distance between the pointer and the thumb start, kept while dragging.
    pub fn grab(&self, x: i32, y: i32) -> i32 {
        self.along(x, y) - self.thumb().0
    }

    /// Position for a thumb dragged to the pointer.
    pub fn dragged(&self, x: i32, y: i32, grab: i32) -> i32 {
        let room = i64::from((self.track() - self.thumb().1).max(1));
        let at = i64::from(self.along(x, y) - grab - BAR).clamp(0, room);
        (at * i64::from((self.total - self.page).max(0)) / room) as i32
    }

    /// Position after one step of an arrow or of the track.
    pub fn stepped(&self, part: Part, line: i32) -> i32 {
        let page = (self.page - line).max(1);
        let delta = match part {
            Part::Less => -line,
            Part::More => line,
            Part::PageLess => -page,
            Part::PageMore => page,
            Part::Thumb => 0,
        };
        (self.pos + delta).clamp(0, (self.total - self.page).max(0))
    }

    pub fn draw(&self, c: &mut Canvas, pressed: Option<Part>) {
        let r = self.rect;
        c.fill(r, 0xe0e0e0);
        let part = |from: i32, len: i32| {
            if self.vertical { Rect::new(r.x, r.y + from, r.w, len) } else { Rect::new(r.x + from, r.y, len, r.h) }
        };
        let (start, len) = self.thumb();
        for (b, which) in [
            (part(0, BAR), Part::Less),
            (part(self.length() - BAR, BAR), Part::More),
            (part(start, len), Part::Thumb),
        ] {
            c.fill(b, FACE);
            let down = pressed == Some(which) && which != Part::Thumb;
            if down { c.pressed(b) } else { c.raised(b) }
            if which == Part::Thumb {
                continue;
            }
            let push = i32::from(down);
            for i in 0..4 {
                let along = if which == Part::Less { 5 + i } else { 10 - i } + push;
                let across = 7 - i + push;
                c.fill(
                    if self.vertical {
                        Rect::new(b.x + across, b.y + along, 1 + 2 * i, 1)
                    } else {
                        Rect::new(b.x + along, b.y + across, 1, 1 + 2 * i)
                    },
                    DARK,
                );
            }
        }
    }
}

/// Result of input on the chrome.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Outside, Used, Run(Cmd) }

#[derive(Default)]
pub struct Chrome {
    /// Open menu.
    pub open: Option<usize>,
    /// Highlighted item of the open menu.
    item: Option<usize>,
    /// Toolbar button held down, and the button under the pointer.
    held: Option<Cmd>,
    hover: Option<Cmd>,
    /// Horizontal extent of the menu titles.
    titles: Vec<(i32, i32)>,
}

impl Chrome {
    pub fn new(f: &mut Fonts) -> Self {
        let mut x = 2;
        let titles = MENUS
            .iter()
            .map(|m| {
                let start = x;
                x += f.width(&label(tr(m.0, m.1)).0) + 14;
                (start, x)
            })
            .collect();
        Chrome { titles, ..Default::default() }
    }

    /// Space left for the picture, borders included.
    pub fn workspace(w: i32, h: i32, s: &State) -> Rect {
        let top = MENU_H + if s.toolbar { TOOL_H } else { 0 };
        let bottom = if s.status { STATUS_H } else { 0 };
        Rect::new(0, top, w, (h - top - bottom).max(0))
    }

    fn tool_rects() -> impl Iterator<Item = (Cmd, Rect)> {
        let mut x = 6;
        TOOLS.iter().filter_map(move |t| {
            let at = x;
            x += if t.is_some() { 24 } else { 8 };
            t.map(|cmd| (cmd, Rect::new(at, MENU_H + 3, 24, 22)))
        })
    }

    fn tool_at(s: &State, x: i32, y: i32) -> Option<Cmd> {
        Self::tool_rects().find(|t| s.toolbar && t.1.contains(x, y)).map(|t| t.0)
    }

    fn title_at(&self, x: i32, y: i32) -> Option<usize> {
        self.titles.iter().position(|t| (0..MENU_H).contains(&y) && x >= t.0 && x < t.1)
    }

    /// Rectangle of the open menu and of each of its items.
    fn drop_down(&self, f: &mut Fonts, w: i32) -> Option<(Rect, Vec<Rect>)> {
        let menu = self.open?;
        let (mut names, mut keys, mut h) = (0, 0, 3);
        for item in MENUS[menu].2 {
            if let Some((_, id, en, key)) = item {
                names = names.max(f.width(&label(tr(id, en)).0));
                keys = keys.max(f.width(key));
            }
            h += if item.is_some() { ITEM_H } else { RULE_H };
        }
        let width = 24 + names + 24 + keys + 12;
        let r = Rect::new(self.titles[menu].0.min(w - width).max(0), MENU_H, width, h + 3);
        let mut y = r.y + 3;
        let rows = MENUS[menu].2.iter().map(|item| {
            let h = if item.is_some() { ITEM_H } else { RULE_H };
            y += h;
            Rect::new(r.x + 3, y - h, width - 6, h)
        });
        Some((r, rows.collect()))
    }

    fn open_menu(&mut self, menu: usize, first: bool) {
        self.open = Some(menu);
        self.item = first.then_some(0);
        self.held = None;
    }

    pub fn close(&mut self) {
        self.open = None;
        self.item = None;
    }

    fn run(&mut self, s: &State, cmd: Cmd) -> Hit {
        if !s.enabled(cmd) {
            return Hit::Used;
        }
        self.close();
        Hit::Run(cmd)
    }

    fn command(&self, item: usize) -> Option<Cmd> {
        MENUS[self.open?].2.get(item).copied().flatten().map(|i| i.0)
    }

    fn item_at(&self, f: &mut Fonts, w: i32, x: i32, y: i32) -> (bool, Option<usize>) {
        let Some((r, rows)) = self.drop_down(f, w) else { return (false, None) };
        let item = rows.iter().position(|r| r.contains(x, y)).filter(|&i| self.command(i).is_some());
        (r.contains(x, y), item)
    }

    pub fn press(&mut self, f: &mut Fonts, s: &State, w: i32, x: i32, y: i32) -> Hit {
        if let Some(menu) = self.title_at(x, y) {
            if self.open == Some(menu) { self.close() } else { self.open_menu(menu, false) }
            return Hit::Used;
        }
        if self.open.is_some() {
            let (inside, item) = self.item_at(f, w, x, y);
            if inside { self.item = item } else { self.close() }
            return Hit::Used;
        }
        self.held = Self::tool_at(s, x, y).filter(|&cmd| s.enabled(cmd));
        let top = MENU_H + if s.toolbar { TOOL_H } else { 0 };
        if y < top { Hit::Used } else { Hit::Outside }
    }

    pub fn release(&mut self, f: &mut Fonts, s: &State, w: i32, x: i32, y: i32) -> Hit {
        if let Some(cmd) = self.held.take() {
            return if Self::tool_at(s, x, y) == Some(cmd) { Hit::Run(cmd) } else { Hit::Used };
        }
        // Works both for click-click and for press-drag-release.
        match self.item_at(f, w, x, y).1.and_then(|i| self.command(i)) {
            Some(cmd) => self.run(s, cmd),
            None if self.open.is_some() => Hit::Used,
            None => Hit::Outside,
        }
    }

    pub fn motion(&mut self, f: &mut Fonts, s: &State, w: i32, x: i32, y: i32) {
        self.hover = Self::tool_at(s, x, y).filter(|_| self.open.is_none());
        if self.open.is_none() {
            return;
        }
        match self.title_at(x, y) {
            Some(menu) if self.open != Some(menu) => self.open_menu(menu, false),
            Some(_) => {}
            None => {
                let (inside, item) = self.item_at(f, w, x, y);
                if inside || item.is_some() {
                    self.item = item;
                }
            }
        }
    }

    pub fn leave(&mut self) {
        self.hover = None;
    }

    /// Handles a key when a menu is open, or Alt+letter and F10 that open one.
    pub fn key(&mut self, s: &State, symbol: u32, alt: bool) -> Hit {
        let letter = char::from_u32(symbol).filter(char::is_ascii_graphic).map(|c| c.to_ascii_lowercase());
        let Some(menu) = self.open else {
            let titles = MENUS.iter().position(|m| alt && letter.is_some() && access_key(tr(m.0, m.1)) == letter);
            return match (symbol, titles) {
                (0xffc7, _) => { self.open_menu(0, true); Hit::Used }
                (_, Some(menu)) => { self.open_menu(menu, true); Hit::Used }
                _ => Hit::Outside,
            };
        };
        let items = MENUS[menu].2;
        let n = items.len();
        match symbol {
            0xff1b | 0xffc7 => self.close(),
            0xff51 => self.open_menu((menu + MENUS.len() - 1) % MENUS.len(), true),
            0xff53 => self.open_menu((menu + 1) % MENUS.len(), true),
            0xff52 | 0xff54 => {
                let step = if symbol == 0xff54 { 1 } else { n - 1 };
                let mut at = self.item.unwrap_or(if step == 1 { n - 1 } else { 0 });
                loop {
                    at = (at + step) % n;
                    if items[at].is_some() {
                        break;
                    }
                }
                self.item = Some(at);
            }
            0xff0d => {
                if let Some(cmd) = self.item.and_then(|i| self.command(i)) {
                    return self.run(s, cmd);
                }
            }
            _ => {
                let found = items.iter().flatten().find(|i| letter.is_some() && access_key(tr(i.1, i.2)) == letter);
                if let Some(item) = found {
                    return self.run(s, item.0);
                }
            }
        }
        Hit::Used
    }

    /// Explanation of what the pointer or the keyboard has selected.
    pub fn hint(&self) -> Option<&'static str> {
        self.item.and_then(|i| self.command(i)).or(self.held).or(self.hover).map(hint)
    }

    pub fn draw(&self, c: &mut Canvas, f: &mut Fonts, s: &State, status: [&str; 4]) {
        c.fill(Rect::new(0, 0, c.w, MENU_H), FACE);
        for (i, (menu, &(x0, x1))) in MENUS.iter().zip(&self.titles).enumerate() {
            let on = self.open == Some(i);
            if on {
                c.fill(Rect::new(x0, 1, x1 - x0, MENU_H - 2), HILITE);
            }
            draw_label(c, f, x0 + 7, 2, tr(menu.0, menu.1), if on { LIGHT } else { DARK });
        }
        if s.toolbar {
            c.fill(Rect::new(0, MENU_H, c.w, TOOL_H), FACE);
            c.rule(0, MENU_H, c.w);
            for (cmd, r) in Self::tool_rects() {
                let down = s.checked(cmd) || (self.held == Some(cmd) && self.hover == Some(cmd));
                if down { c.pressed(r) } else { c.raised(r) }
                let push = i32::from(down);
                let (x, y) = (r.x + 4 + push, r.y + 3 + push);
                let art = icons::tool(cmd);
                if s.enabled(cmd) {
                    c.art(x, y, art, icons::color);
                } else {
                    let ink = |b: u8| icons::color(b).filter(|&c| c != LIGHT);
                    c.art(x + 1, y + 1, art, |b| ink(b).map(|_| LIGHT));
                    c.art(x, y, art, |b| ink(b).map(|_| SHADOW));
                }
            }
        }
        if s.status {
            self.draw_status(c, f, status);
        }
        self.draw_menu(c, f, s);
    }

    fn draw_status(&self, c: &mut Canvas, f: &mut Fonts, status: [&str; 4]) {
        let y = c.h - STATUS_H;
        c.fill(Rect::new(0, y, c.w, STATUS_H), FACE);
        let mut right = c.w - 2;
        for (text, width) in status[1..].iter().zip([96, 52, 72]).rev() {
            let r = Rect::new(right - width, y + 2, width, STATUS_H - 3);
            c.sunken(r);
            let text = f.fit(text, width - 8);
            f.text(c, r.x + 4, r.y + 1, &text, DARK);
            right -= width + 2;
        }
        let r = Rect::new(2, y + 2, right - 2, STATUS_H - 3);
        c.sunken(r);
        let text = f.fit(self.hint().unwrap_or(status[0]), r.w - 8);
        f.text(c, r.x + 4, r.y + 1, &text, DARK);
    }

    fn draw_menu(&self, c: &mut Canvas, f: &mut Fonts, s: &State) {
        let (Some(menu), Some((r, rows))) = (self.open, self.drop_down(f, c.w)) else { return };
        c.fill(r, FACE);
        c.raised(r);
        for (i, (item, row)) in MENUS[menu].2.iter().zip(rows).enumerate() {
            let Some((cmd, id, en, key)) = *item else {
                c.rule(row.x, row.y + RULE_H / 2 - 1, row.w);
                continue;
            };
            let on = self.item == Some(i);
            if on {
                c.fill(row, HILITE);
            }
            let text = tr(id, en);
            let y = row.y + (ITEM_H - LINE_H) / 2;
            let key_x = row.x + row.w - 9 - f.width(key);
            let mut line = |c: &mut Canvas, d: i32, ink: u32| {
                draw_label(c, f, row.x + 21 + d, y + d, text, ink);
                f.text(c, key_x + d, y + d, key, ink);
                if s.checked(cmd) {
                    c.art(row.x + 6 + d, row.y + 5 + d, &icons::CHECK, |b| (b == b'#').then_some(ink));
                }
            };
            match (s.enabled(cmd), on) {
                (true, true) => line(c, 0, LIGHT),
                (true, false) => line(c, 0, DARK),
                (false, true) => line(c, 0, SHADOW),
                (false, false) => {
                    line(c, 1, LIGHT);
                    line(c, 0, SHADOW);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: State = State {
        image: true, several: true, fit: false, actual: false, slideshow: false, toolbar: true, status: true,
    };

    #[test]
    fn access_keys_are_unique() {
        let unique = |labels: Vec<&str>| {
            let mut keys: Vec<_> = labels.iter().map(|l| access_key(l).expect(l)).collect();
            let n = keys.len();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), n, "{labels:?}");
        };
        unique(MENUS.iter().map(|m| m.0).collect());
        unique(MENUS.iter().map(|m| m.1).collect());
        for menu in MENUS {
            unique(menu.2.iter().flatten().map(|i| i.1).collect());
            unique(menu.2.iter().flatten().map(|i| i.2).collect());
        }
    }

    #[test]
    fn menus_fit_in_the_smallest_window() {
        let mut f = Fonts::load();
        let mut chrome = Chrome::new(&mut f);
        for menu in 0..MENUS.len() {
            chrome.open_menu(menu, true);
            let (r, _) = chrome.drop_down(&mut f, crate::x::MIN_W).unwrap();
            assert!(r.x + r.w <= crate::x::MIN_W && r.y + r.h <= crate::x::MIN_H, "{r:?}");
        }
        let last = Chrome::tool_rects().last().unwrap().1;
        assert!(last.x + last.w <= crate::x::MIN_W);
    }

    #[test]
    fn keyboard_runs_menu_items() {
        let mut chrome = Chrome::new(&mut Fonts::load());
        assert_eq!(chrome.key(&ALL, 0xff54, false), Hit::Outside);
        assert_eq!(chrome.key(&ALL, 0xffc7, false), Hit::Used);
        // The separator after the first item is skipped.
        chrome.key(&ALL, 0xff54, false);
        assert_eq!(chrome.key(&ALL, 0xff0d, false), Hit::Run(Cmd::Previous));
        assert_eq!(chrome.open, None);
        chrome.key(&ALL, 0xffc7, false);
        chrome.key(&ALL, 0xff51, false);
        assert_eq!(chrome.key(&ALL, 0xff0d, false), Hit::Run(Cmd::About));
    }

    #[test]
    fn disabled_commands_do_nothing() {
        let mut chrome = Chrome::new(&mut Fonts::load());
        let none = State { toolbar: true, ..Default::default() };
        chrome.open_menu(2, true);
        assert_eq!(chrome.key(&none, 0xff0d, false), Hit::Used);
        assert_eq!(chrome.open, Some(2));
    }

    #[test]
    fn toolbar_button_needs_release_inside() {
        let mut f = Fonts::load();
        let mut chrome = Chrome::new(&mut f);
        let r = Chrome::tool_rects().next().unwrap().1;
        chrome.press(&mut f, &ALL, 400, r.x + 5, r.y + 5);
        assert_eq!(chrome.release(&mut f, &ALL, 400, 300, 200), Hit::Used);
        chrome.press(&mut f, &ALL, 400, r.x + 5, r.y + 5);
        assert_eq!(chrome.release(&mut f, &ALL, 400, r.x + 6, r.y + 5), Hit::Run(Cmd::Open));
    }

    #[test]
    fn scroll_bar_reaches_both_ends() {
        let rect = Rect::new(10, 20, 200, BAR);
        let mut bar = ScrollBar { rect, vertical: false, total: 1000, page: 200, pos: 0 };
        assert_eq!(bar.hit(12, 25), Some(Part::Less));
        assert_eq!(bar.hit(205, 25), Some(Part::More));
        assert_eq!(bar.hit(30, 25), Some(Part::Thumb));
        assert_eq!(bar.hit(150, 25), Some(Part::PageMore));
        let grab = bar.grab(30, 25);
        assert_eq!(bar.dragged(30, 25, grab), 0);
        assert_eq!(bar.dragged(900, 25, grab), 800);
        bar.pos = 790;
        assert_eq!(bar.stepped(Part::More, 32), 800);
        assert_eq!(bar.stepped(Part::PageLess, 32), 790 - 168);
    }
}
