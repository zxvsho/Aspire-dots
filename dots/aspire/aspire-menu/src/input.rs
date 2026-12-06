//! Traducción de eventos de teclado a acciones de la interfaz.
//!
//! Atajos del menú:
//! - Escape: cerrar
//! - Up/Down: mover selección
//! - Left: retroceder (limpiar query, salir de Engine, o subir nivel)
//! - Right: activar
//! - Home/End: primera/última
//! - Tab / Shift+Tab: siguiente/anterior
//! - Enter: activar
//! - Backspace: borrar carácter
//! - Ctrl+U: limpiar query
//! - Resto de texto imprimible: escribir búsqueda

use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Exit,
    MoveSelection(isize),
    First,
    Last,
    Backspace,
    Clear,
    Activate,
    GoBack,
    Text(char),
    None,
}

pub fn translate(event: &KeyEvent, modifiers: &Modifiers) -> Action {
    let sym = event.keysym;
    let ctrl_alt = modifiers.ctrl || modifiers.alt || modifiers.logo;

    if sym == Keysym::Escape {
        return Action::Exit;
    }
    if ctrl_alt {
        if sym == Keysym::u || sym == Keysym::U {
            return Action::Clear;
        }
        return Action::None;
    }
    if sym == Keysym::Up {
        return Action::MoveSelection(-1);
    }
    if sym == Keysym::Down {
        return Action::MoveSelection(1);
    }
    if sym == Keysym::Left {
        return Action::GoBack;
    }
    if sym == Keysym::Right {
        return Action::Activate;
    }
    if sym == Keysym::Home {
        return Action::First;
    }
    if sym == Keysym::End {
        return Action::Last;
    }
    if sym == Keysym::BackSpace {
        return Action::Backspace;
    }
    if sym == Keysym::Return || sym == Keysym::KP_Enter {
        return Action::Activate;
    }
    if sym == Keysym::Tab {
        return Action::MoveSelection(if modifiers.shift { -1 } else { 1 });
    }
    if modifiers.ctrl && (sym == Keysym::u || sym == Keysym::U) {
        return Action::Clear;
    }
    if modifiers.ctrl || modifiers.alt || modifiers.logo {
        return Action::None;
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
    fn flechas_navegan() {
        let modifiers = Modifiers::default();
        assert_eq!(
            translate(&key(Keysym::Down, None), &modifiers),
            Action::MoveSelection(1)
        );
        assert_eq!(
            translate(&key(Keysym::Up, None), &modifiers),
            Action::MoveSelection(-1)
        );
    }

    #[test]
    fn tab_y_shift_tab() {
        let normal = Modifiers::default();
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(
            translate(&key(Keysym::Tab, None), &normal),
            Action::MoveSelection(1)
        );
        assert_eq!(
            translate(&key(Keysym::Tab, None), &shift),
            Action::MoveSelection(-1)
        );
    }

    #[test]
    fn hjkl_con_modificadores_no_tienen_atajo() {
        let modifiers = [
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            Modifiers {
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                logo: true,
                ..Modifiers::default()
            },
        ];
        for modifier in modifiers {
            for sym in [Keysym::h, Keysym::j, Keysym::k, Keysym::l] {
                assert_eq!(translate(&key(sym, None), &modifier), Action::None);
            }
        }
    }

    #[test]
    fn texto_normal_se_escribe() {
        assert_eq!(
            translate(&key(Keysym::a, Some("a")), &Modifiers::default()),
            Action::Text('a')
        );
        assert_eq!(
            translate(&key(Keysym::space, Some(" ")), &Modifiers::default()),
            Action::Text(' ')
        );
    }

    #[test]
    fn atajos_con_ctrl_no_escriben() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        assert_eq!(
            translate(&key(Keysym::u, Some("u")), &ctrl),
            Action::Clear
        );
        assert_eq!(
            translate(&key(Keysym::a, Some("a")), &ctrl),
            Action::None
        );
    }
}