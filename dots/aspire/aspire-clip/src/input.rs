//! Traducción de eventos de teclado a acciones de la interfaz.
//!
//! Atajos de aspire-clip (los documentados en el Manual):
//! - Enter / KP_Enter: copiar lo seleccionado y cerrar
//! - Escape: cerrar sin copiar
//! - ↑ / ↓: mover la selección
//! - Ctrl+Backspace: borrar la palabra anterior
//! - Backspace: borrar el último carácter
//! - Resto de texto imprimible: escribir en la búsqueda

use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Exit,
    MoveSelection(isize),
    Backspace,
    /// Borra la palabra anterior a la posición del cursor.
    DeleteWord,
    Clear,
    Activate,
    Text(char),
    None,
}

pub fn translate(event: &KeyEvent, modifiers: &Modifiers) -> Action {
    let sym = event.keysym;

    if sym == Keysym::Escape {
        return Action::Exit;
    }
    if modifiers.ctrl && sym == Keysym::BackSpace {
        return Action::DeleteWord;
    }
    if modifiers.ctrl || modifiers.alt || modifiers.logo {
        return Action::None;
    }
    match sym {
        Keysym::Up => return Action::MoveSelection(-1),
        Keysym::Down => return Action::MoveSelection(1),
        Keysym::BackSpace => return Action::Backspace,
        Keysym::Return | Keysym::KP_Enter => return Action::Activate,
        _ => {}
    }

    if let Some(text) = &event.utf8 {
        if let Some(ch) = text.chars().next() {
            if !ch.is_control() {
                return Action::Text(ch);
            }
        }
    }

    Action::None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(sym: Keysym, utf8: Option<&str>) -> KeyEvent {
        KeyEvent {
            time: 0,
            raw_code: 0,
            keysym: sym,
            utf8: utf8.map(str::to_string),
        }
    }

    #[test]
    fn escape_sale() {
        assert_eq!(
            translate(&key(Keysym::Escape, None), &Modifiers::default()),
            Action::Exit
        );
    }

    #[test]
    fn enter_copia() {
        let modifiers = Modifiers::default();
        assert_eq!(
            translate(&key(Keysym::Return, None), &modifiers),
            Action::Activate
        );
        assert_eq!(
            translate(&key(Keysym::KP_Enter, None), &modifiers),
            Action::Activate
        );
    }

    #[test]
    fn flechas_navegan() {
        let plain = Modifiers::default();
        assert_eq!(
            translate(&key(Keysym::Up, None), &plain),
            Action::MoveSelection(-1)
        );
        assert_eq!(
            translate(&key(Keysym::Down, None), &plain),
            Action::MoveSelection(1)
        );
    }

    #[test]
    fn hjkl_con_modificadores_no_tienen_atajo() {
        let modifiers = [
            Modifiers { ctrl: true, ..Default::default() },
            Modifiers { alt: true, ..Default::default() },
            Modifiers { logo: true, ..Default::default() },
        ];
        for modifier in modifiers {
            for sym in [Keysym::h, Keysym::j, Keysym::k, Keysym::l] {
                assert_eq!(translate(&key(sym, None), &modifier), Action::None);
            }
        }
    }

    #[test]
    fn ctrl_backspace_borra_palabra() {
        let ctrl = Modifiers { ctrl: true, ..Default::default() };
        assert_eq!(
            translate(&key(Keysym::BackSpace, None), &ctrl),
            Action::DeleteWord
        );
    }

    #[test]
    fn texto_imprimible_escribe() {
        let plain = Modifiers::default();
        assert_eq!(
            translate(&key(Keysym::a, Some("a")), &plain),
            Action::Text('a')
        );
    }

    #[test]
    fn modificadores_solos_no_escriben() {
        let ctrl = Modifiers { ctrl: true, ..Default::default() };
        assert_eq!(translate(&key(Keysym::u, Some("u")), &ctrl), Action::None);
    }
}
