//! aspire-clip — portapapeles con vista previa (MangoWC/Wayland).
//!
//! Superficie layer-shell fija 880×520. Sin estado residente: se lanza,
//! copia con Enter/clic y muere. El historial lo mantiene cliphist
//! (vigilante `wl-paste --watch` en el autostart del compositor).

mod clipboard;
mod input;
mod theme;
mod ui;
mod wayland;

fn main() {
    if let Err(error) = wayland::run() {
        eprintln!("aspire-clip: {error}");
        std::process::exit(1);
    }
}
