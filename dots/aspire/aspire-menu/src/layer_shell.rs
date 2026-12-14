//! Creación y configuración de la superficie `wlr-layer-shell`.
//!
//! Ancho fijo de 320 px, alto dinámico según el contenido. Capa `Overlay`
//! sin anclas (el compositor centra la superficie) con foco exclusivo de
//! teclado.

use smithay_client_toolkit::reexports::client::{Dispatch, QueueHandle};
use smithay_client_toolkit::reexports::protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;
use smithay_client_toolkit::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerShell, LayerSurface, LayerSurfaceData,
};
use smithay_client_toolkit::shell::WaylandSurface;

use crate::theme;

/// Crea una superficie en la capa Overlay, centrada (sin anclas), de ancho
/// fijo `SURFACE_W`, alto `height` (se ajusta dinámicamente con `set_size`)
/// y foco exclusivo de teclado.
pub fn create<State>(
    qh: &QueueHandle<State>,
    surface: smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface,
    layer_shell: &LayerShell,
    height: u32,
) -> LayerSurface
where
    State: Dispatch<ZwlrLayerSurfaceV1, LayerSurfaceData> + 'static,
{
    let layer = layer_shell.create_layer_surface(
        qh,
        surface,
        Layer::Overlay,
        // Mismo namespace que el aspire-menu real: así las reglas del
        // compositor (p. ej. MangoWC `layer_rule=no_animation:1,layer_name:aspire-menu`)
        // se aplican igual que en la versión original.
        // Cámbialo por "aspire-menu" si quieres distinguirlos.
        Some("aspire-menu"),
        None,
    );

    // Sin anclas: el compositor centra la superficie (igual que en el menu real).
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.set_size(theme::SURFACE_W, height);
    // No reservar espacio: el menú se superpone a las ventanas normales.
    layer.set_exclusive_zone(-1);

    // El primer commit sin buffer es obligatorio para que el compositor envíe
    // el configure inicial.
    layer.commit();

    layer
}
