mod chrome;
mod draw;
mod icons;
mod load;
mod ruztpi;
mod view;
mod x;

use chrome::{tr, Chrome, Cmd, Hit, Part, ScrollBar, State, BAR};
use draw::{Canvas, Fonts, Rect, DARK, FACE, LINE_H};
use image::{imageops, RgbImage};
use ruztpi_dialog::{FileDialog, FileIcon, Outcome};
use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use view::{View, Zoom, BACKGROUND};
use x::{Res, Surface, X};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
};

const MAX_WIDTH: i32 = 1024;
const MAX_HEIGHT: i32 = 768;
/// Window size without a picture.
const EMPTY: (i32, i32) = (480, 360);
/// Room for the taskbar and the window frame.
const DESKTOP: (i32, i32) = (20, 60);
const SLIDE_INTERVAL: Duration = Duration::from_secs(3);
/// Still time after scrolling before the picture is scaled smoothly.
const REFINE_DELAY: Duration = Duration::from_millis(250);
const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_INTERVAL: Duration = Duration::from_millis(60);
const TICK: Duration = Duration::from_millis(10);
const DOUBLE_CLICK: u32 = 400;
const ZOOM_STEP: f32 = 1.25;
/// Pixels per scroll bar arrow or wheel step.
const LINE: i32 = 32;
const ABOUT: (i32, i32) = (340, 150);
const ABOUT_OK: Rect = Rect { x: 130, y: 114, w: 80, h: 24 };

struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    /// The decoded image as shown, rotation included, or why it cannot be shown.
    /// `None` until a file is opened.
    image: Option<Result<RgbImage, String>>,
}

impl Viewer {
    fn picture(&self) -> Option<&RgbImage> {
        self.image.as_ref()?.as_ref().ok()
    }

    /// Always moves to `index`: a broken file shows its error and never blocks navigation.
    fn load(&mut self, index: usize) {
        self.index = index;
        // Free the old image first; two large photos may not fit in memory together.
        self.image = None;
        let image = load::decode(&self.files[index]);
        if let Err(error) = &image {
            eprintln!("rpv: {}: {error}", self.files[index].display());
        }
        self.image = Some(image);
    }

    fn name(&self) -> String {
        self.files.get(self.index).map_or_else(String::new, |path| {
            path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
        })
    }

    fn title(&self) -> String {
        let app = tr("Ruztpi Picture Viewer", "Ruztpi Picture Viewer");
        if self.files.is_empty() { app.into() } else { format!("{} - {app}", self.name()) }
    }
}

enum Dialog {
    Open(Box<FileDialog>),
    /// Whether the OK button is held down.
    About(bool),
}

/// What the pointer drags or holds in the workspace.
#[derive(Clone, Copy)]
enum Grab {
    Picture(i32, i32),
    Bar { vertical: bool, part: Part, offset: i32 },
}

struct App {
    x: X,
    fonts: Fonts,
    main: Surface,
    chrome: Chrome,
    viewer: Viewer,
    view: View,
    /// The picture as last scaled, ready to be copied under the menus.
    scaled: Option<Vec<u32>>,
    draft: bool,
    refine_at: Option<Instant>,
    dialog: Option<(Surface, Dialog)>,
    grab: Option<Grab>,
    repeat_at: Option<Instant>,
    click: (u32, i32, i32),
    slide_at: Option<Instant>,
    fullscreen: bool,
    toolbar: bool,
    status: bool,
    running: bool,
}

impl App {
    fn new(argument: Option<&Path>) -> Res<Self> {
        let x = X::open()?;
        let mut fonts = Fonts::load();
        let (files, index) = argument.map_or((Vec::new(), 0), load::collect_files);
        let mut viewer = Viewer { files, index, image: None };
        if !viewer.files.is_empty() {
            viewer.load(index);
        }
        let mut size = EMPTY;
        if let Some(image) = viewer.picture() {
            // Everything around the picture, borders included.
            let all = State { toolbar: true, status: true, ..Default::default() };
            let around = MAX_HEIGHT - Chrome::workspace(0, MAX_HEIGHT, &all).h;
            let limit = (
                (x.screen.0 - DESKTOP.0).min(MAX_WIDTH).max(x::MIN_W),
                (x.screen.1 - DESKTOP.1).min(MAX_HEIGHT).max(x::MIN_H),
            );
            size = (
                (image.width() as i32).saturating_add(4).clamp(EMPTY.0.min(limit.0), limit.0),
                (image.height() as i32).saturating_add(4 + around).clamp(EMPTY.1.min(limit.1), limit.1),
            );
        }
        let main = x.window(size.0, size.1, &viewer.title(), &icons::app_icon(), None)?;
        let chrome = Chrome::new(&mut fonts);
        let mut app = App {
            x, fonts, main, chrome, viewer,
            view: View::new(1, 1),
            scaled: None,
            draft: false,
            refine_at: None,
            dialog: None,
            grab: None,
            repeat_at: None,
            click: (0, 0, 0),
            slide_at: None,
            fullscreen: false,
            toolbar: true,
            status: true,
            running: true,
        };
        app.layout();
        Ok(app)
    }

    fn state(&self) -> State {
        let picture = self.viewer.picture();
        State {
            image: picture.is_some(),
            several: self.viewer.files.len() > 1,
            fit: picture.is_some() && !matches!(self.view.zoom, Zoom::Fixed(_)),
            actual: picture.is_some_and(|image| self.view.scale(image) == 1.0),
            slideshow: self.slide_at.is_some(),
            toolbar: self.toolbar,
            status: self.status,
        }
    }

    /// Area for the picture and its scroll bars.
    fn area(&self) -> Rect {
        let (w, h) = (self.main.canvas.w, self.main.canvas.h);
        if self.fullscreen {
            return Rect::new(0, 0, w, h);
        }
        let r = Chrome::workspace(w, h, &self.state());
        Rect::new(r.x + 2, r.y + 2, (r.w - 4).max(1), (r.h - 4).max(1))
    }

    /// Which scroll bars are needed. One bar takes room that can make the other necessary.
    fn bars(&self) -> (bool, bool) {
        let (Some(image), Zoom::Fixed(_), false) = (self.viewer.picture(), self.view.zoom, self.fullscreen) else {
            return (false, false);
        };
        let (w, h) = self.view.content(image);
        let area = self.area();
        let across = w > area.w || (h > area.h && w > area.w - BAR);
        let down = h > area.h || (across && h > area.h - BAR);
        (across, down)
    }

    /// Fits the view to the window; call after anything that changes sizes or the zoom.
    fn layout(&mut self) {
        let area = self.area();
        let (across, down) = self.bars();
        let w = area.w - if down { BAR } else { 0 };
        let h = area.h - if across { BAR } else { 0 };
        self.view.resize(self.viewer.picture(), w.max(1) as usize, h.max(1) as usize);
        self.scaled = None;
        self.draft = false;
        self.refine_at = None;
    }

    fn scroll_bar(&self, vertical: bool) -> Option<ScrollBar> {
        let (across, down) = self.bars();
        if !(if vertical { down } else { across }) {
            return None;
        }
        let image = self.viewer.picture()?;
        let area = self.area();
        let (content, pos) = (self.view.content(image), self.view.scroll(image));
        let (w, h) = (self.view.width as i32, self.view.height as i32);
        Some(if vertical {
            let rect = Rect::new(area.x + w, area.y, BAR, h);
            ScrollBar { rect, vertical, total: content.1, page: h, pos: pos.1 }
        } else {
            let rect = Rect::new(area.x, area.y + h, w, BAR);
            ScrollBar { rect, vertical, total: content.0, page: w, pos: pos.0 }
        })
    }

    /// Redraws quickly now and smoothly once the picture rests.
    fn scrolled(&mut self) {
        self.scaled = None;
        self.draft = true;
        self.refine_at = Some(Instant::now() + REFINE_DELAY);
    }

    fn pan(&mut self, dx: i32, dy: i32) {
        if let Some(Ok(image)) = &self.viewer.image {
            if self.view.pan(image, dx as f32, dy as f32) {
                self.scrolled();
            }
        }
    }

    fn scroll_to(&mut self, vertical: bool, to: i32) {
        if let Some(Ok(image)) = &self.viewer.image {
            let (x, y) = self.view.scroll(image);
            let (nx, ny) = if vertical { (x, to) } else { (to, y) };
            if (nx, ny) != (x, y) {
                self.view.scroll_to(image, nx, ny);
                self.scrolled();
            }
        }
    }

    fn load(&mut self, index: usize) -> Res<()> {
        self.x.set_busy(self.main.win, true)?;
        self.viewer.load(index);
        self.x.set_busy(self.main.win, false)?;
        self.x.set_title(self.main.win, &self.viewer.title())?;
        self.view.zoom = Zoom::Auto;
        self.grab = None;
        if self.slide_at.is_some() {
            self.slide_at = Some(Instant::now() + SLIDE_INTERVAL);
        }
        self.layout();
        Ok(())
    }

    fn step(&mut self, forward: bool) -> Res<()> {
        let n = self.viewer.files.len();
        if n < 2 {
            return Ok(());
        }
        self.load((self.viewer.index + if forward { 1 } else { n - 1 }) % n)
    }

    fn rotate(&mut self, right: bool) {
        if let Some(Ok(image)) = &mut self.viewer.image {
            *image = if right { imageops::rotate90(image) } else { imageops::rotate270(image) };
            self.view.recentre(image);
            self.layout();
        }
    }

    fn zoom(&mut self, change: impl Fn(&mut View, &RgbImage)) {
        if let Some(Ok(image)) = &self.viewer.image {
            change(&mut self.view, image);
            self.layout();
        }
    }

    fn set_fullscreen(&mut self, on: bool) -> Res<()> {
        self.fullscreen = on;
        self.chrome.close();
        self.grab = None;
        self.x.set_fullscreen(self.main.win, on)?;
        self.layout();
        Ok(())
    }

    fn show_dialog(&mut self, dialog: Dialog, size: (i32, i32), title: &str) -> Res<()> {
        let surface = self.x.window(size.0, size.1, title, &icons::app_icon(), Some(self.main.win))?;
        self.dialog = Some((surface, dialog));
        self.slide_at = None;
        self.grab = None;
        self.repeat_at = None;
        self.chrome.leave();
        Ok(())
    }

    fn close_dialog(&mut self) -> Res<()> {
        if let Some((surface, _)) = self.dialog.take() {
            self.x.conn.destroy_window(surface.win)?;
        }
        self.repeat_at = None;
        Ok(())
    }

    fn run(&mut self, cmd: Cmd) -> Res<()> {
        if !self.state().enabled(cmd) {
            return Ok(());
        }
        match cmd {
            Cmd::Open => {
                let current = self.viewer.files.get(self.viewer.index).and_then(|p| p.parent());
                let dir = current
                    .map(Path::to_path_buf)
                    .or_else(|| env::var_os("HOME").map(PathBuf::from))
                    .unwrap_or_else(|| PathBuf::from("/"));
                let files = FileDialog::open(&dir)
                    .extensions(&["jpg", "jpeg", "png", "bmp", "gif"])
                    .type_label("JPEG, PNG, BMP, GIF")
                    .icon(FileIcon::Picture);
                let dialog = Dialog::Open(Box::new(files));
                self.show_dialog(dialog, (ruztpi_dialog::WIDTH, ruztpi_dialog::HEIGHT), tr("Buka", "Open"))?;
            }
            Cmd::Previous => self.step(false)?,
            Cmd::Next => self.step(true)?,
            Cmd::Exit => self.running = false,
            Cmd::ZoomIn => self.zoom(|view, image| view.zoom_by(image, ZOOM_STEP)),
            Cmd::ZoomOut => self.zoom(|view, image| view.zoom_by(image, 1.0 / ZOOM_STEP)),
            Cmd::Actual => self.zoom(|view, image| view.set_zoom(image, 1.0)),
            Cmd::Fit => self.zoom(|view, _| view.zoom = Zoom::Fit),
            Cmd::FullScreen => self.set_fullscreen(!self.fullscreen)?,
            Cmd::SlideShow => {
                self.slide_at = match self.slide_at {
                    Some(_) => None,
                    None => Some(Instant::now() + SLIDE_INTERVAL),
                };
            }
            Cmd::Toolbar => {
                self.toolbar = !self.toolbar;
                self.layout();
            }
            Cmd::StatusBar => {
                self.status = !self.status;
                self.layout();
            }
            Cmd::RotateLeft => self.rotate(false),
            Cmd::RotateRight => self.rotate(true),
            Cmd::About => {
                self.show_dialog(Dialog::About(false), ABOUT, tr("Tentang rpv", "About rpv"))?;
            }
        }
        Ok(())
    }

    fn key(&mut self, key: &KeyPressEvent) -> Res<()> {
        let symbol = self.x.symbol(key);
        let has = |m: ModMask| u16::from(key.state) & u16::from(m) != 0;
        let (shift, ctrl, alt) = (has(ModMask::SHIFT), has(ModMask::CONTROL), has(ModMask::M1));
        if !self.fullscreen {
            match self.chrome.key(&self.state(), symbol, alt) {
                Hit::Outside => {}
                Hit::Used => return Ok(()),
                Hit::Run(cmd) => return self.run(cmd),
            }
        }
        if alt {
            return Ok(());
        }
        if ctrl {
            return match symbol {
                0x6f | 0x4f => self.run(Cmd::Open),
                _ => Ok(()),
            };
        }
        let page = (self.view.width as i32 / 4, self.view.height as i32 / 4);
        match symbol {
            0xff51 if shift => self.pan(-page.0, 0),
            0xff53 if shift => self.pan(page.0, 0),
            0xff52 => self.pan(0, -page.1),
            0xff54 => self.pan(0, page.1),
            0xff51 | 0xff55 | 0x70 | 0x50 => self.run(Cmd::Previous)?,
            0xff53 | 0xff56 | 0x6e | 0x4e => self.run(Cmd::Next)?,
            0xff50 if self.viewer.files.len() > 1 => self.load(0)?,
            0xff57 if self.viewer.files.len() > 1 => self.load(self.viewer.files.len() - 1)?,
            0x2b | 0x3d => self.run(Cmd::ZoomIn)?,
            0x2d => self.run(Cmd::ZoomOut)?,
            0x31 => self.run(Cmd::Actual)?,
            0x66 | 0x46 => self.run(Cmd::Fit)?,
            0x6c | 0x4c => self.run(Cmd::RotateLeft)?,
            0x72 | 0x52 => self.run(Cmd::RotateRight)?,
            0x20 => self.run(Cmd::SlideShow)?,
            0xffc8 => self.run(Cmd::FullScreen)?,
            0xff1b if self.fullscreen => self.set_fullscreen(false)?,
            0xff1b if self.slide_at.is_some() => self.slide_at = None,
            0xff1b | 0x71 | 0x51 => self.running = false,
            _ => {}
        }
        Ok(())
    }

    fn is_double(&mut self, e: &ButtonPressEvent) -> bool {
        let (x, y) = (i32::from(e.event_x), i32::from(e.event_y));
        let (time, px, py) = self.click;
        let double = e.time.wrapping_sub(time) < DOUBLE_CLICK && (x - px).abs() < 4 && (y - py).abs() < 4;
        // A third click starts over.
        self.click = if double { (0, i32::MIN / 2, 0) } else { (e.time, x, y) };
        double
    }

    fn press(&mut self, e: &ButtonPressEvent) -> Res<()> {
        let (x, y) = (i32::from(e.event_x), i32::from(e.event_y));
        match e.detail {
            1 => {}
            4 | 5 if self.chrome.open.is_none() => {
                let down = e.detail == 5;
                if u16::from(e.state) & u16::from(ModMask::CONTROL) != 0 {
                    return self.run(if down { Cmd::ZoomOut } else { Cmd::ZoomIn });
                }
                self.pan(0, if down { 3 * LINE } else { -3 * LINE });
                return Ok(());
            }
            _ => return Ok(()),
        }
        if !self.fullscreen {
            let state = self.state();
            if self.chrome.press(&mut self.fonts, &state, self.main.canvas.w, x, y) == Hit::Used {
                return Ok(());
            }
        }
        for vertical in [false, true] {
            let Some(bar) = self.scroll_bar(vertical) else { continue };
            if let Some(part) = bar.hit(x, y) {
                self.grab = Some(Grab::Bar { vertical, part, offset: bar.grab(x, y) });
                self.scroll_to(vertical, bar.stepped(part, LINE));
                self.repeat_at = Some(Instant::now() + REPEAT_DELAY);
                return Ok(());
            }
        }
        if self.area().contains(x, y) {
            if self.is_double(e) {
                return self.run(Cmd::FullScreen);
            }
            self.grab = Some(Grab::Picture(x, y));
        }
        Ok(())
    }

    fn motion(&mut self, x: i32, y: i32) {
        match self.grab {
            Some(Grab::Picture(px, py)) => {
                self.pan(px - x, py - y);
                self.grab = Some(Grab::Picture(x, y));
            }
            Some(Grab::Bar { vertical, part: Part::Thumb, offset }) => {
                if let Some(bar) = self.scroll_bar(vertical) {
                    self.scroll_to(vertical, bar.dragged(x, y, offset));
                }
            }
            Some(_) => {}
            None if !self.fullscreen => {
                let state = self.state();
                self.chrome.motion(&mut self.fonts, &state, self.main.canvas.w, x, y);
            }
            None => {}
        }
    }

    fn release(&mut self, x: i32, y: i32) -> Res<()> {
        self.repeat_at = None;
        if self.grab.take().is_some() || self.fullscreen {
            return Ok(());
        }
        let state = self.state();
        match self.chrome.release(&mut self.fonts, &state, self.main.canvas.w, x, y) {
            Hit::Run(cmd) => self.run(cmd),
            _ => Ok(()),
        }
    }

    fn dialog_event(&mut self, event: &Event) -> Res<()> {
        let double = match event {
            Event::ButtonPress(e) if e.detail == 1 => self.is_double(e),
            _ => false,
        };
        let symbol = match event {
            Event::KeyPress(e) => self.x.symbol(e),
            _ => 0,
        };
        let Some((surface, dialog)) = &mut self.dialog else { return Ok(()) };
        let mut outcome = Outcome::Stay;
        match (event, dialog) {
            (Event::Expose(_), _) => surface.expose(),
            (Event::ClientMessage(_), _) => outcome = Outcome::Cancel,
            (Event::KeyPress(e), Dialog::Open(d)) => {
                let ctrl = u16::from(e.state) & u16::from(ModMask::CONTROL | ModMask::M1) != 0;
                outcome = d.key(symbol, ctrl);
            }
            (Event::KeyPress(_), Dialog::About(_)) if matches!(symbol, 0xff0d | 0xff1b | 0x20) => {
                outcome = Outcome::Cancel;
            }
            (Event::ButtonPress(e), Dialog::Open(d)) => match e.detail {
                1 => {
                    outcome = d.press(e.event_x.into(), e.event_y.into(), double);
                    self.repeat_at = Some(Instant::now() + REPEAT_DELAY);
                }
                4 | 5 => d.wheel(e.detail == 5),
                _ => {}
            },
            (Event::ButtonPress(e), Dialog::About(held)) => {
                *held = e.detail == 1 && ABOUT_OK.contains(e.event_x.into(), e.event_y.into());
            }
            (Event::MotionNotify(e), Dialog::Open(d)) => d.motion(e.event_x.into(), e.event_y.into()),
            (Event::ButtonRelease(e), dialog) if e.detail == 1 => {
                self.repeat_at = None;
                let (x, y) = (e.event_x.into(), e.event_y.into());
                match dialog {
                    Dialog::Open(d) => outcome = d.release(x, y),
                    Dialog::About(held) => {
                        if std::mem::take(held) && ABOUT_OK.contains(x, y) {
                            outcome = Outcome::Cancel;
                        }
                    }
                }
            }
            _ => {}
        }
        match outcome {
            Outcome::Stay => Ok(()),
            Outcome::Cancel => self.close_dialog(),
            Outcome::Accept(path) => {
                self.close_dialog()?;
                let (files, index) = load::collect_files(&path);
                self.viewer.files = files;
                self.load(index)
            }
        }
    }

    fn event(&mut self, event: Event) -> Res<()> {
        let window = match &event {
            Event::KeyPress(e) => e.event,
            Event::ButtonPress(e) | Event::ButtonRelease(e) => e.event,
            Event::MotionNotify(e) => e.event,
            Event::LeaveNotify(e) => e.event,
            Event::Expose(e) => e.window,
            Event::ConfigureNotify(e) => e.window,
            Event::ClientMessage(e) if e.data.as_data32()[0] == self.x.a.WM_DELETE_WINDOW => e.window,
            Event::MappingNotify(_) => return self.x.load_keys(),
            // For example a window that vanished while a request was on its way.
            Event::Error(e) => {
                eprintln!("rpv: X11 {:?}", e.error_kind);
                return Ok(());
            }
            _ => return Ok(()),
        };
        if window != self.main.win {
            if self.dialog.as_ref().is_some_and(|d| d.0.win == window) {
                return self.dialog_event(&event);
            }
            return Ok(());
        }
        match event {
            Event::Expose(_) => self.main.expose(),
            Event::ConfigureNotify(e) => {
                let (w, h) = (i32::from(e.width), i32::from(e.height));
                if (w, h) != (self.main.canvas.w, self.main.canvas.h) {
                    self.main.canvas = Canvas::new(w, h);
                    self.layout();
                }
            }
            // The main window waits while a dialog is open.
            _ if self.dialog.is_some() => {
                if let (Event::ButtonPress(_), Some((dialog, _))) = (&event, &self.dialog) {
                    let raise = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
                    self.x.conn.configure_window(dialog.win, &raise)?;
                }
            }
            Event::ClientMessage(_) => self.running = false,
            Event::KeyPress(e) => self.key(&e)?,
            Event::ButtonPress(e) => self.press(&e)?,
            Event::MotionNotify(e) => self.motion(e.event_x.into(), e.event_y.into()),
            Event::ButtonRelease(e) if e.detail == 1 => self.release(e.event_x.into(), e.event_y.into())?,
            Event::LeaveNotify(_) => self.chrome.leave(),
            _ => {}
        }
        Ok(())
    }

    fn draw(&mut self) {
        let area = self.area();
        let state = self.state();
        let background = if self.fullscreen { DARK } else { BACKGROUND };
        let picture = Rect::new(area.x, area.y, self.view.width as i32, self.view.height as i32);
        let bars = [self.scroll_bar(false), self.scroll_bar(true)];
        let c = &mut self.main.canvas;
        if !self.fullscreen {
            c.field(Rect::new(area.x - 2, area.y - 2, area.w + 4, area.h + 4), FACE);
        }
        match &self.viewer.image {
            Some(Ok(image)) => {
                let (view, draft) = (&self.view, self.draft);
                let scaled = self.scaled.get_or_insert_with(|| view.render(image, background, draft));
                c.blit(picture, scaled);
            }
            Some(Err(error)) => {
                c.fill(area, background);
                let title = tr("Tidak dapat membuka", "Cannot open");
                let text = format!("{title} {}\n{error}", self.viewer.name());
                let lines = self.fonts.wrap(&text, area.w - 48);
                let widest = lines.iter().map(|l| self.fonts.width(l)).max().unwrap_or(0);
                let (w, h) = (widest + 32, lines.len() as i32 * (LINE_H + 2) + 24);
                let r = Rect::new(area.x + (area.w - w) / 2, area.y + ((area.h - h) / 2).max(0), w, h);
                c.fill(r, FACE);
                c.raised(r);
                for (i, line) in lines.iter().enumerate() {
                    self.fonts.text(c, r.x + 16, r.y + 12 + i as i32 * (LINE_H + 2), line, DARK);
                }
            }
            None => c.fill(area, background),
        }
        if self.fullscreen {
            return;
        }
        for bar in bars.iter().flatten() {
            let pressed = match self.grab {
                Some(Grab::Bar { vertical, part, .. }) if vertical == bar.vertical => Some(part),
                _ => None,
            };
            bar.draw(c, pressed);
        }
        let mut status = [String::new(), String::new(), String::new(), String::new()];
        if self.viewer.files.is_empty() {
            status[0] = tr("Ctrl+O untuk membuka gambar", "Ctrl+O opens an image").into();
        } else {
            status[0] = self.viewer.name();
            status[3] = format!("{} / {}", self.viewer.index + 1, self.viewer.files.len());
        }
        if let Some(image) = self.viewer.picture() {
            status[1] = format!("{} x {}", image.width(), image.height());
            status[2] = format!("{:.0}%", self.view.scale(image) * 100.0);
        }
        self.chrome.draw(c, &mut self.fonts, &state, status.each_ref().map(String::as_str));
    }

    fn draw_dialog(&mut self) {
        let Some((surface, dialog)) = &mut self.dialog else { return };
        let (c, f) = (&mut surface.canvas, &mut self.fonts);
        match dialog {
            Dialog::Open(d) => c.px.copy_from_slice(d.render()),
            Dialog::About(held) => {
                c.fill(Rect::new(0, 0, c.w, c.h), FACE);
                for (i, &px) in icons::app_icon()[260..].iter().enumerate() {
                    if px != 0 {
                        c.set(20 + i as i32 % 32, 18 + i as i32 / 32, px & 0xffffff);
                    }
                }
                let version = concat!("rpv ", env!("CARGO_PKG_VERSION"));
                for (i, line) in [
                    tr("Ruztpi Picture Viewer", "Ruztpi Picture Viewer"),
                    version,
                    tr("Untuk Raspberry Pi 1 dan Alpine Linux", "For Raspberry Pi 1 and Alpine Linux"),
                    tr("Lisensi MIT", "MIT license"),
                ].iter().enumerate() {
                    f.text(c, 68, 18 + i as i32 * 18, line, DARK);
                }
                c.rule(10, 100, c.w - 20);
                draw::button(c, f, ABOUT_OK, "OK", *held);
            }
        }
    }

    /// Runs what is due and returns when to wake up next.
    fn timers(&mut self) -> Res<Option<Instant>> {
        let now = Instant::now();
        let due = |at: Option<Instant>| at.is_some_and(|at| at <= now);
        if due(self.refine_at) {
            self.refine_at = None;
            if self.draft {
                self.draft = false;
                self.scaled = None;
            }
        }
        if due(self.repeat_at) {
            let held = match (&mut self.dialog, self.grab) {
                (Some((_, Dialog::Open(d))), _) => d.repeat(),
                (None, Some(Grab::Bar { vertical, part, .. })) if part != Part::Thumb => {
                    if let Some(bar) = self.scroll_bar(vertical) {
                        self.scroll_to(vertical, bar.stepped(part, LINE));
                    }
                    true
                }
                _ => false,
            };
            self.repeat_at = held.then(|| now + REPEAT_INTERVAL);
        }
        if due(self.slide_at) {
            self.step(true)?;
        }
        Ok([self.refine_at, self.repeat_at, self.slide_at].into_iter().flatten().min())
    }

    fn main_loop(&mut self) -> Res<()> {
        while self.running {
            while let Some(event) = self.x.conn.poll_for_event()? {
                self.event(event)?;
            }
            let wake = self.timers()?;
            self.draw();
            self.x.present(&mut self.main)?;
            self.draw_dialog();
            if let Some((surface, _)) = &mut self.dialog {
                self.x.present(surface)?;
            }
            self.x.conn.flush()?;
            if !self.running {
                break;
            }
            match wake {
                // Sleeps in the kernel until something happens: no CPU use while idle.
                None => {
                    let event = self.x.conn.wait_for_event()?;
                    self.event(event)?;
                }
                Some(at) => {
                    while Instant::now() < at {
                        if let Some(event) = self.x.conn.poll_for_event()? {
                            self.event(event)?;
                            break;
                        }
                        thread::sleep(TICK.min(at.saturating_duration_since(Instant::now())));
                    }
                }
            }
        }
        Ok(())
    }
}

fn main() {
    let argument = env::args_os().nth(1).map(PathBuf::from);
    if let Err(error) = App::new(argument.as_deref()).and_then(|mut app| app.main_loop()) {
        eprintln!("rpv: {error}");
        std::process::exit(1);
    }
}
