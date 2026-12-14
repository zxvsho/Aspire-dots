//! aspire-menu
//!
//! Prototipo de menú global para Aspire usando Wayland layer-shell.
//! Menú fijo de 320 px, alto dinámico, cabecera de búsqueda y niveles
//! reales tomados de `menu.toml`.
//
//! Modos de arranque:
//!   aspire-menu           abre el menú raíz.
//!   aspire-menu --bench N mide N frames de renderizado.
//!   aspire-menu --help    muestra ayuda.

mod bench;
mod input;
mod layer_shell;
mod menu;
mod renderer;
mod text;
mod theme;
mod ui;
mod wayland; // <-- nuevo modelo y lógica de menú

fn main() {
    let mut args = std::env::args().skip(1);

    match args.next().as_deref() {
        Some("--check") => match menu::MenuTree::load(args.next().as_deref()) {
            Ok(menu) => println!(
                "Menú válido: {} niveles, {} acciones.",
                menu.levels.len(),
                menu.actions.len()
            ),
            Err(error) => {
                eprintln!("aspire-menu: {error}");
                std::process::exit(2);
            }
        },
        Some("--bench") => {
            let frames = args
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(500);
            bench::run(frames);
        }
        Some("--help") | Some("-h") => {
            println!(
                "aspire-menu\n\n\
                 Uso:\n  \
                 aspire-menu            abre el menú raíz\n  \
                 aspire-menu --check [RUTA] valida el TOML sin abrir Wayland\n  \
                 aspire-menu --bench N  mide N frames de renderizado\n  \
                 aspire-menu --help     muestra esta ayuda\n\n\
                 El límite de carga Acer solo aparece si está disponible y habilitado.\n\
                 Requiere una sesión Wayland con zwlr_layer_shell_v1 (MangoWC, Sway, Hyprland)."
            );
        }
        Some(other) => {
            eprintln!("aspire-menu: opción desconocida «{other}»");
            std::process::exit(2);
        }
        None => {
            if let Err(error) = wayland::run() {
                eprintln!("aspire-menu: {error}");
                std::process::exit(1);
            }
        }
    }
}
