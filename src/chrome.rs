//! The menus and toolbar of this application, drawn by `ruztpi-ui`.

use crate::icons;
pub use ruztpi_ui::{tr, Part, ScrollBar, BAR};

pub type Chrome = ruztpi_ui::Chrome<Cmd>;
pub type Hit = ruztpi_ui::Hit<Cmd>;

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

impl ruztpi_ui::State<Cmd> for State {
    fn enabled(&self, cmd: Cmd) -> bool {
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

    fn toolbar(&self) -> bool {
        self.toolbar
    }

    fn status_bar(&self) -> bool {
        self.status
    }
}

type Item = ruztpi_ui::Item<Cmd>;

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

pub static LAYOUT: ruztpi_ui::Layout<Cmd> = ruztpi_ui::Layout {
    menus: &MENUS,
    tools: &TOOLS,
    icon: icons::tool,
    color: icons::color,
    hint,
    fields: &[96, 52, 72],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Fonts;
    use ruztpi_ui::chrome::access_key;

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
        let mut chrome = Chrome::new(&LAYOUT, &mut f);
        for menu in 0..MENUS.len() {
            chrome.open_menu(menu, true);
            let (r, _) = chrome.drop_down(&mut f, crate::x::MIN_W).unwrap();
            assert!(r.x + r.w <= crate::x::MIN_W && r.y + r.h <= crate::x::MIN_H, "{r:?}");
        }
        let last = chrome.tool_rects().last().unwrap().1;
        assert!(last.x + last.w <= crate::x::MIN_W);
    }

    #[test]
    fn keyboard_runs_menu_items() {
        let mut chrome = Chrome::new(&LAYOUT, &mut Fonts::load());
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
        let mut chrome = Chrome::new(&LAYOUT, &mut Fonts::load());
        let none = State { toolbar: true, ..Default::default() };
        chrome.open_menu(2, true);
        assert_eq!(chrome.key(&none, 0xff0d, false), Hit::Used);
        assert_eq!(chrome.open, Some(2));
    }

    #[test]
    fn toolbar_button_needs_release_inside() {
        let mut f = Fonts::load();
        let mut chrome = Chrome::new(&LAYOUT, &mut f);
        let r = chrome.tool_rects().next().unwrap().1;
        chrome.press(&mut f, &ALL, 400, r.x + 5, r.y + 5);
        assert_eq!(chrome.release(&mut f, &ALL, 400, 300, 200), Hit::Used);
        chrome.press(&mut f, &ALL, 400, r.x + 5, r.y + 5);
        assert_eq!(chrome.release(&mut f, &ALL, 400, r.x + 6, r.y + 5), Hit::Run(Cmd::Open));
    }
}
