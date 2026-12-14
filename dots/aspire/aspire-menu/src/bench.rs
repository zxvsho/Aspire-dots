//! Benchmark local de renderizado (sin Wayland).
//!
//! Sirve para medir el coste de CPU de un frame completo, que es lo que
//! ocurre en cada pulsación de tecla durante la navegación. No forma parte
//! del bucle normal de la aplicación.

use std::time::Instant;

use tiny_skia::PixmapMut;

use crate::menu::MenuTree;
use crate::renderer;
use crate::text::TextEngine;
use crate::theme;
use crate::ui::{self, UiState};

pub fn run(frames: u32) {
    let frames = frames.max(1);
    let width = theme::SURFACE_W;
    let height = theme::SURFACE_H_MAX;
    let mut canvas = vec![0u8; (width as usize) * (height as usize) * 4];
    let mut text = TextEngine::new();
    let tree = MenuTree::load(None).unwrap_or_else(|e| {
        eprintln!("bench: no pude cargar menu.toml: {e}");
        std::process::exit(1);
    });
    let mut state = UiState::new(tree);

    // Calentamiento: carga de fuentes y caché de glifos.
    for _ in 0..3 {
        let mut pixmap = PixmapMut::from_bytes(&mut canvas, width, height)
            .expect("el lienzo del benchmark debe tener el tamaño correcto");
        ui::draw(&mut pixmap, &mut text, &state);
    }

    let start = Instant::now();
    for index in 0..frames as usize {
        state.current = index % 9;
        state.query.clear();

        let mut pixmap = PixmapMut::from_bytes(&mut canvas, width, height)
            .expect("el lienzo del benchmark debe tener el tamaño correcto");
        ui::draw(&mut pixmap, &mut text, &state);
        renderer::swizzle_rb(&mut canvas);
    }
    let elapsed = start.elapsed();
    let per_frame = elapsed.as_secs_f64() * 1000.0 / frames as f64;

    println!(
        "bench: {frames} frames en {elapsed:.3?} ({per_frame:.3} ms/frame)",
        elapsed = elapsed
    );
}
