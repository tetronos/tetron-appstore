//! The Store's help view (ASSTO-002): the keys and the commands, from the
//! same text as `tetron-appstore help`. Arrows and the wheel scroll; Esc,
//! F1 or a click closes it.

use crate::cli;
use crate::screen::{Cell, Screen};
use crate::theme::Palette;

pub struct HelpView {
    scroll: usize,
}

/// The lines the view shows.
pub fn lines() -> Vec<String> {
    let mut v: Vec<String> = cli::KEYS.lines().map(String::from).collect();
    v.push(String::new());
    v.push("Commands (tetron-appstore help COMMAND for more):".into());
    v.extend(cli::COMMANDS.iter().map(|c| format!("  tetron-appstore {}", c.usage)));
    v
}

impl HelpView {
    pub fn new() -> Self {
        HelpView { scroll: 0 }
    }

    pub fn scroll(&mut self, down: bool, h: i32) {
        let max = lines().len().saturating_sub((h - 4).max(1) as usize);
        self.scroll = if down { (self.scroll + 1).min(max) } else { self.scroll.saturating_sub(1) };
    }

    pub fn render(&self, s: &mut Screen, p: &Palette) {
        let (w, h) = (s.w, s.h);
        s.fill(0, 0, w, h, p.fg, p.panel);
        s.text(1, 0, "tetron-appstore help", p.accent, p.panel);
        let close = "Esc: close";
        s.text((w - close.len() as i32 - 1).max(0), 0, close, p.dim, p.panel);
        for x in 0..w {
            s.set(x, 1, Cell { ch: '\u{2500}', fg: p.dim, bg: p.panel });
        }
        for (i, l) in lines().iter().skip(self.scroll).take((h - 2).max(0) as usize).enumerate() {
            let fg = if l.ends_with(':') { p.accent } else { p.fg };
            s.text(1, 2 + i as i32, l, fg, p.panel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_shows_the_keys_and_every_command() {
        let mut s = Screen::new(100, 60);
        HelpView::new().render(&mut s, &Palette::default());
        let all: String = (0..60).map(|y| s.row(y) + "\n").collect();
        assert!(all.contains("F1, ?, [ Help ]") && all.contains("Alt+O, right click"));
        for c in cli::COMMANDS {
            assert!(all.contains(&format!("tetron-appstore {}", c.usage)), "{}", c.name);
        }
    }

    #[test]
    fn scroll_stops_at_the_end() {
        let mut v = HelpView::new();
        for _ in 0..500 {
            v.scroll(true, 10);
        }
        assert_eq!(v.scroll, lines().len() - 6);
        v.scroll(false, 10);
        assert_eq!(v.scroll, lines().len() - 7);
    }
}
