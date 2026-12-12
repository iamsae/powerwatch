//! Tray icon whose picture is the live wattage, drawn from a tiny 3x5 pixel font (no font files, no allocations
//! beyond one 32x32 RGBA buffer per update).

use std::sync::mpsc::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayCmd {
    ShowBasic,
    ShowAdvanced,
    Quit,
}

const SIZE: usize = 32;

fn glyph(c: char) -> Option<(&'static [u8; 5], usize)> {
    // Each row is 3 bits wide (bit 2 = left pixel). '.' is 1 pixel wide.
    const D: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b111, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b001, 0b001, 0b001],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
    ];
    const DOT: [u8; 5] = [0, 0, 0, 0, 1];
    const DASH: [u8; 5] = [0, 0, 0b111, 0, 0];
    match c {
        '0'..='9' => Some((&D[c as usize - '0' as usize], 3)),
        '.' => Some((&DOT, 1)),
        '-' => Some((&DASH, 3)),
        _ => None,
    }
}

/// Text shown inside the icon: one decimal under 10 W, whole watts above, "--" when unknown.
pub fn watt_label(w: Option<f32>) -> String {
    match w {
        None => "--".into(),
        Some(w) if w >= 999.5 => "999".into(),
        Some(w) if w < 10.0 => format!("{w:.1}"),
        Some(w) => format!("{w:.0}"),
    }
}

fn colour_for(w: Option<f32>) -> [u8; 3] {
    match w {
        None => [90, 90, 100],
        Some(w) if w < 15.0 => [30, 140, 80],
        Some(w) if w < 35.0 => [200, 130, 20],
        Some(_) => [190, 50, 50],
    }
}

pub fn render_icon(w: Option<f32>) -> (Vec<u8>, u32, u32) {
    let text = watt_label(w);
    let glyphs: Vec<_> = text.chars().filter_map(glyph).collect();
    let [r, g, b] = colour_for(w);
    let mut px = vec![0u8; SIZE * SIZE * 4];

    // Rounded square background.
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x.min(SIZE - 1 - x), y.min(SIZE - 1 - y));
            if dx + dy < 3 {
                continue; // clip the corners
            }
            let i = (y * SIZE + x) * 4;
            px[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }

    // Layout: glyph widths plus 1px gaps, scaled as large as fits in 28 px.
    let total: usize = glyphs.iter().map(|g| g.1).sum::<usize>() + glyphs.len().saturating_sub(1);
    if total == 0 {
        return (px, SIZE as u32, SIZE as u32);
    }
    let scale = (28 / total).clamp(1, 5);
    let (tw, th) = (total * scale, 5 * scale);
    let (mut x0, y0) = ((SIZE - tw) / 2, (SIZE - th) / 2);
    for (rows, width) in glyphs {
        for (ry, row) in rows.iter().enumerate() {
            for cx in 0..width {
                if row & (1 << (width - 1 - cx)) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let (x, y) = (x0 + cx * scale + sx, y0 + ry * scale + sy);
                            let i = (y * SIZE + x) * 4;
                            px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                        }
                    }
                }
            }
        }
        x0 += (width + 1) * scale;
    }
    (px, SIZE as u32, SIZE as u32)
}

fn build(tx: Sender<TrayCmd>, wake: impl Fn() + Send + Sync + Clone + 'static) -> Option<TrayIcon> {
    let show_basic = MenuItem::new("Open Basic", true, None);
    let show_adv = MenuItem::new("Open Advanced", true, None);
    let quit = MenuItem::new("Quit PowerWatch", true, None);
    let menu = Menu::new();
    menu.append_items(&[&show_basic, &show_adv, &PredefinedMenuItem::separator(), &quit]).ok()?;

    let (basic_id, adv_id, quit_id) = (show_basic.id().clone(), show_adv.id().clone(), quit.id().clone());
    {
        let (tx, wake) = (tx.clone(), wake.clone());
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let cmd = if e.id == basic_id {
                TrayCmd::ShowBasic
            } else if e.id == adv_id {
                TrayCmd::ShowAdvanced
            } else if e.id == quit_id {
                TrayCmd::Quit
            } else {
                return;
            };
            let _ = tx.send(cmd);
            wake();
        }));
    }
    // Left click (Windows / macOS) opens the Basic window.
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: tray_icon::MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } = e {
            let _ = tx.send(TrayCmd::ShowBasic);
            wake();
        }
    }));

    let (px, w, h) = render_icon(None);
    let icon = Icon::from_rgba(px, w, h).ok()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("PowerWatch")
        .with_icon(icon)
        .build()
        .ok()?;
    Some(tray)
}

fn apply(tray: &TrayIcon, watts: Option<f32>, source: &str) {
    let (px, w, h) = render_icon(watts);
    if let Ok(icon) = Icon::from_rgba(px, w, h) {
        let _ = tray.set_icon(Some(icon));
    }
    let tip = match watts {
        Some(w) => format!("PowerWatch: {w:.1} W ({source})"),
        None => "PowerWatch: no power reading available".to_string(),
    };
    let _ = tray.set_tooltip(Some(tip));
    #[cfg(target_os = "macos")]
    tray.set_title(Some(match watts {
        Some(w) => format!("{w:.1} W"),
        None => "-- W".to_string(),
    }));
}

// ---------------------------------------------------------------- Windows / macOS: tray lives on the UI thread

#[cfg(not(target_os = "linux"))]
pub struct Tray {
    tray: TrayIcon,
    last: Option<String>,
}

#[cfg(not(target_os = "linux"))]
impl Tray {
    pub fn new(tx: Sender<TrayCmd>, wake: impl Fn() + Send + Sync + Clone + 'static) -> Option<Self> {
        build(tx, wake).map(|tray| Self { tray, last: None })
    }

    pub fn set_watts(&mut self, watts: Option<f32>, source: &str) {
        let key = format!("{}|{source}", watt_label(watts));
        if self.last.as_deref() != Some(&key) {
            apply(&self.tray, watts, source);
            self.last = Some(key);
        }
    }
}

// ---------------------------------------------------------------- Linux: GTK needs its own thread + main loop

#[cfg(target_os = "linux")]
thread_local! {
    static TRAY: std::cell::RefCell<Option<TrayIcon>> = const { std::cell::RefCell::new(None) };
}

#[cfg(target_os = "linux")]
pub struct Tray {
    last: Option<String>,
}

#[cfg(target_os = "linux")]
impl Tray {
    pub fn new(tx: Sender<TrayCmd>, wake: impl Fn() + Send + Sync + Clone + 'static) -> Option<Self> {
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<bool>(1);
        std::thread::Builder::new()
            .name("powerwatch-tray".into())
            .stack_size(1024 * 1024)
            .spawn(move || {
                if gtk::init().is_err() {
                    let _ = ready_tx.send(false);
                    return;
                }
                match build(tx, wake) {
                    Some(tray) => {
                        TRAY.with(|t| *t.borrow_mut() = Some(tray));
                        let _ = ready_tx.send(true);
                        gtk::main(); // blocks; wakes only for D-Bus / menu events
                    }
                    None => {
                        let _ = ready_tx.send(false);
                    }
                }
            })
            .ok()?;
        match ready_rx.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(true) => Some(Self { last: None }),
            _ => None,
        }
    }

    pub fn set_watts(&mut self, watts: Option<f32>, source: &str) {
        let key = format!("{}|{source}", watt_label(watts));
        if self.last.as_deref() == Some(&key) {
            return;
        }
        self.last = Some(key);
        let source = source.to_string();
        // Runs inside the GTK thread's main loop; no polling timer needed.
        gtk::glib::MainContext::default().invoke(move || {
            TRAY.with(|t| {
                if let Some(tray) = t.borrow().as_ref() {
                    apply(tray, watts, &source);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(watt_label(None), "--");
        assert_eq!(watt_label(Some(7.46)), "7.5");
        assert_eq!(watt_label(Some(12.4)), "12");
        assert_eq!(watt_label(Some(1500.0)), "999");
    }

    #[test]
    fn icon_has_expected_size_and_white_text_pixels() {
        for w in [None, Some(0.0), Some(7.5), Some(12.0), Some(123.0), Some(999.0)] {
            let (px, ww, hh) = render_icon(w);
            assert_eq!((ww, hh), (32, 32));
            assert_eq!(px.len(), 32 * 32 * 4);
            assert!(px.chunks(4).any(|p| p == [255, 255, 255, 255]), "text should be drawn for {w:?}");
        }
    }
}
