use aspire_core::colors::{load_theme_colors, RgbColor, ThemeColors};
use loom_core::color::{contrast_ratio, Rgb};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chrome {
    pub background: (u8, u8, u8),
    pub panel: (u8, u8, u8),
    pub foreground: (u8, u8, u8),
    pub muted: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub border: (u8, u8, u8),
    pub urgent: (u8, u8, u8),
    pub primary_text: (u8, u8, u8),
}

fn rgb(color: Option<RgbColor>, fallback: (u8, u8, u8)) -> (u8, u8, u8) {
    color
        .map(|color| (color.r, color.g, color.b))
        .unwrap_or(fallback)
}

pub fn from_colors(colors: &ThemeColors) -> Chrome {
    let accent = rgb(colors.active, (126, 181, 143));
    let black = Rgb::new(0, 0, 0);
    let white = Rgb::new(255, 255, 255);
    let accent_rgb = Rgb::new(accent.0, accent.1, accent.2);
    let primary_text = if let Some(text) = colors
        .selectedtext
        .filter(|text| contrast_ratio(Rgb::new(text.r, text.g, text.b), accent_rgb) >= 4.5)
    {
        (text.r, text.g, text.b)
    } else if contrast_ratio(black, accent_rgb) >= contrast_ratio(white, accent_rgb) {
        (0, 0, 0)
    } else {
        (255, 255, 255)
    };
    Chrome {
        background: rgb(colors.background_alt, (24, 24, 28)),
        panel: rgb(colors.background.or(colors.background_alt), (24, 24, 28)),
        foreground: rgb(colors.foreground, (226, 226, 230)),
        muted: rgb(colors.ansi[8], (128, 128, 136)),
        accent,
        border: rgb(colors.selected, (74, 76, 84)),
        urgent: rgb(colors.urgent, (210, 92, 92)),
        primary_text,
    }
}

pub fn start_watch(tx: Sender<crate::app::Action>) -> (Arc<AtomicBool>, JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        let initial_colors = load_theme_colors();
        let mut previous = from_colors(&initial_colors);
        report_roles(&initial_colors, previous);
        if tx.send(crate::app::Action::ThemeChanged(previous)).is_err() {
            eprintln!("[loom-gui] coordinator channel closed before initial chrome snapshot");
            return;
        }
        while !thread_stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_secs(1));
            if thread_stop.load(Ordering::Acquire) {
                break;
            }
            let colors = load_theme_colors();
            let current = from_colors(&colors);
            if current != previous {
                previous = current;
                report_roles(&colors, current);
                if tx.send(crate::app::Action::ThemeChanged(current)).is_err() {
                    break;
                }
            }
        }
    });
    (stop, handle)
}

fn report_roles(colors: &ThemeColors, chrome: Chrome) {
    let role = |color: Option<RgbColor>, fallback: (u8, u8, u8)| match color {
        Some(color) => format!("#{:02x}{:02x}{:02x} loaded", color.r, color.g, color.b),
        None => format!(
            "#{:02x}{:02x}{:02x} fallback",
            fallback.0, fallback.1, fallback.2
        ),
    };
    eprintln!(
        "[chrome] source=aspire_core::colors::load_theme_colors background_alt={} foreground={} color8={} active={} selected={} urgent={} primary_text=#{:02x}{:02x}{:02x}",
        role(colors.background_alt, (24, 24, 28)),
        role(colors.foreground, (226, 226, 230)),
        role(colors.ansi[8], (128, 128, 136)),
        role(colors.active, (126, 181, 143)),
        role(colors.selected, (74, 76, 84)),
        role(colors.urgent, (210, 92, 92)),
        chrome.primary_text.0,
        chrome.primary_text.1,
        chrome.primary_text.2,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_theme_roles_use_the_defined_fallbacks() {
        let chrome = from_colors(&ThemeColors::default());
        assert_eq!(chrome.background, (24, 24, 28));
        assert_eq!(chrome.foreground, (226, 226, 230));
        assert_eq!(chrome.muted, (128, 128, 136));
        assert_eq!(chrome.accent, (126, 181, 143));
        assert_eq!(chrome.border, (74, 76, 84));
        assert_eq!(chrome.urgent, (210, 92, 92));
        assert!(
            contrast_ratio(
                Rgb::new(0, 0, 0),
                Rgb::new(chrome.accent.0, chrome.accent.1, chrome.accent.2)
            ) > 4.5
        );
    }
}
