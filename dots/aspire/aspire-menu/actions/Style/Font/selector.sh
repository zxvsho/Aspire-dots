#!/bin/bash

# ─── Rutas ──────────────────────────────────────────────
set -o pipefail
DOTFILES="$HOME/.dots"
FONTS_DIR="$DOTFILES/scripts/Style/Fonts"
EXCLUDE_LIST="$FONTS_DIR/exclude.list"

THEME_DIR="$HOME/.config/theme"
FONT_CONF="$THEME_DIR/font.conf"
ROFI_FONT="$HOME/.config/rofi/fonts/font.rasi"

FOOT_CONF="$HOME/.config/foot/foot.ini"
GHOSTTY_CONF="$HOME/.config/ghostty/config"
KITTY_CONF="$HOME/.config/kitty/kitty.conf"
ALACRITTY_CONF="$HOME/.config/alacritty/alacritty.toml"
RIO_CONF="$HOME/.config/rio/config.toml"
MAKO_CONF="$HOME/.config/mako/config"
ROFI_CONF="$HOME/.config/rofi/config.rasi"

ROFI_THEME_SELECTOR="$HOME/.config/rofi/launchers/selector/style.rasi"

mkdir -p "$THEME_DIR" || exit 1
[[ -r "$EXCLUDE_LIST" ]] || EXCLUDE_LIST=/dev/null

if [[ ${1:-} == --departure || ${1:-} == --meslo || ${1:-} == --iosevka ]]; then
    case "$1" in
        --meslo)   profile=meslo;          familia="MesloLGS Nerd Font" ;;
        --iosevka) profile=iosevka;        familia="Iosevka Nerd Font" ;;
        *)         profile=departure-mono; familia="DepartureMono Nerd Font" ;;
    esac
    bundled="$DOTFILES/assets/fonts/$profile"
    if [[ -d "$bundled" ]]; then
        installed="${XDG_DATA_HOME:-$HOME/.local/share}/fonts/aspire/$profile"
        for file in "$bundled"/*; do
            install -Dm644 "$file" "$installed/${file##*/}" || exit 1
        done
        fc-cache -f "$installed" || exit 1
    elif ! grep -qi "^$familia" <<< "$(fc-list : family)"; then
        notify-send "Fuentes" "Instala $familia (paquete de Nerd Fonts)." 2>/dev/null
        exit 1
    fi
    font_mono="$familia Mono"
    font_ui="$familia Propo"
else

# ─── 1. Detectar familias Nerd Font con ambas variantes (Mono + Propo) ───
# Familia base = nombre sin "Propo" al final. Solo mostramos las que
# tienen entrada Mono Y entrada Propo instaladas.
mapfile -t todas < <(fc-list : family | tr "," "\n" | grep -i "nerd font" | sed "s/^ *//;s/ *$//" | sort -u | grep -vFf "$EXCLUDE_LIST")

declare -A tiene_mono
declare -A tiene_propo

for f in "${todas[@]}"; do
    if [[ "$f" == *" Propo" ]]; then
        base="${f% Propo}"
        tiene_propo["$base"]=1
    elif [[ "$f" == *" Mono" ]]; then
        tiene_mono["${f% Mono}"]="$f"
    elif [[ -z "${tiene_mono[$f]:-}" ]]; then
        tiene_mono["$f"]="$f"
    fi
done

familias=()
for base in "${!tiene_mono[@]}"; do
    if [[ -n "${tiene_propo[$base]}" ]]; then
        familias+=("$base")
    fi
done

if [[ ${#familias[@]} -eq 0 ]]; then    
notify-send "Fuentes" "No hay ninguna Nerd Font con variante Mono + Propo instalada." 2>/dev/null
    exit 1
fi

lista=$(printf "%s\n" "${familias[@]}" | sort -u)

# ─── 2. Elegir familia ──────────────────────────────────
if [[ ${1:-} == --family ]]; then
    familia="${2:-}"
    if ! grep -Fx -- "$familia" <<< "$lista" >/dev/null; then
        notify-send "Fuentes" "Faltan las variantes Mono y Propo de $familia."
        exit 1
    fi
else
    familia=$(echo "$lista" | rofi -dmenu -i -p "Elige fuente (Nerd Font):" -theme "$ROFI_THEME_SELECTOR")
fi

if [[ -z "$familia" ]]; then exit 0; fi

font_mono="${tiene_mono[$familia]}"
font_ui="$familia Propo"
fi

# ─── 3. Actualizar font.conf central ───────────────────
touch "$FONT_CONF"

for par in "FONT_MONO=$font_mono" "FONT_UI=$font_ui"; do
    campo="${par%%=*}"
    valor="${par#*=}"
    if grep -q "^${campo}=" "$FONT_CONF" 2>/dev/null; then
        sed -i "s|^${campo}=.*|${campo}=\"${valor}\"|" "$FONT_CONF"
    else
        echo "${campo}=\"${valor}\"" >> "$FONT_CONF"
    fi
done

FONT_UI="$font_ui"
FONT_MONO="$font_mono"
mkdir -p "$HOME/.config/color-engine" || exit 1
printf '%s\n' "$FONT_UI" > "$HOME/.config/color-engine/font-global" || exit 1

# ─── 4. Regenerar font.rasi para rofi (UI, proporcional) ──
mkdir -p "$(dirname "$ROFI_FONT")"
cat > "$ROFI_FONT" << RASIEOF
* {
    font: "${FONT_UI} 10";
}
RASIEOF

# ─── 5. Aplicar Mono a terminales ──────────────────────
# foot — no soporta hot-reload, solo editamos el archivo
if [[ -f "$FOOT_CONF" ]]; then
    sed -i "s|^font=[^,:]*|font=${FONT_MONO}|" "$FOOT_CONF"
fi

# ghostty — hot-reload vía SIGUSR2
if [[ -f "$GHOSTTY_CONF" ]]; then
    sed -i "s|^font-family[[:space:]]*=.*|font-family = \"${FONT_MONO}\"|" "$GHOSTTY_CONF"
    pkill -u "$UID" -SIGUSR2 -x ghostty 2>/dev/null
fi

    # kitty — hot-reload via SIGUSR1
    if [[ -f "$KITTY_CONF" ]]; then
        if grep -q "^font_family " "$KITTY_CONF" 2>/dev/null; then
            sed -i "s|^font_family .*|font_family ${FONT_MONO}|" "$KITTY_CONF"
        else
            sed -i "1i font_family ${FONT_MONO}" "$KITTY_CONF"
        fi
        pkill -u "$UID" -SIGUSR1 -x kitty 2>/dev/null
    fi

# alacritty — live_config_reload automático
if [[ -f "$ALACRITTY_CONF" ]]; then
    if grep -q "^\s*normal\.family" "$ALACRITTY_CONF" 2>/dev/null; then
        sed -i "s|^\s*normal\.family.*|  normal.family = \"${FONT_MONO}\"|" "$ALACRITTY_CONF"
    else
        sed -i "/^\[font\]/a\  normal.family = \"${FONT_MONO}\"" "$ALACRITTY_CONF"
    fi
fi


# Rio — actualiza [fonts] (familia) en config.toml (recarga en vivo)
if [[ -f "$RIO_CONF" ]]; then
    python3 - "$RIO_CONF" "$font_mono" << 'INNERPY'
import re, sys
path, font = sys.argv[1], sys.argv[2]
text = open(path).read()

m = re.search(r'(?ms)^(\[fonts\]\n)(.*?)(?=^\[|\Z)', text)
if m:
    start_body = m.start(2)
    end_body = m.end(2)
    body = m.group(2)
    if re.search(r'^family\s*=', body, re.M):
        body = re.sub(r'^family\s*=\s*".*"', 'family = "%s"' % font, body, count=1, flags=re.M)
    else:
        body = body.rstrip('\n') + '\n' + 'family = "%s"' % font + '\n'
    text = text[:start_body] + body + text[end_body:]
else:
    if not text.endswith('\n'):
        text += '\n'
    text += '\n[fonts]\nfamily = "%s"\n' % font

open(path, "w").write(text)
INNERPY
fi

# Rofi y Fuzzel — conservan el tamaño existente.
if [[ -f "$ROFI_CONF" ]]; then
    sed -Ei "s|^([[:space:]]*font:[[:space:]]*\")[^\"]+( [0-9.]+\";)|\1${FONT_UI}\2|" "$ROFI_CONF"
fi
if [[ -f "$HOME/.config/fuzzel/fuzzel.ini" ]]; then
    sed -i "s|^font=[^,:]*|font=${FONT_UI}|" "$HOME/.config/fuzzel/fuzzel.ini"
fi

# ─── 6. Aplicar Propo a UI ──────────────────────────────
# mako
if [[ -f "$MAKO_CONF" ]]; then
    if grep -q "^font=" "$MAKO_CONF" 2>/dev/null; then
        sed -Ei "s|^font=.*( [0-9.]+)$|font=${FONT_UI}\1|" "$MAKO_CONF"
    else
        echo "font=${FONT_UI} 10" >> "$MAKO_CONF"
    fi
    makoctl reload 2>/dev/null
fi

for version in gtk-3.0 gtk-4.0; do
    gtk_conf="$HOME/.config/$version/settings.ini"
    mkdir -p "$(dirname "$gtk_conf")"
    if [[ ! -f "$gtk_conf" ]]; then
        printf '[Settings]\n' > "$gtk_conf"
    fi
    if grep -q '^gtk-font-name=' "$gtk_conf"; then
        sed -Ei "s|^gtk-font-name=.*[^0-9.]( [0-9.]+)$|gtk-font-name=${FONT_UI}\1|; /^gtk-font-name=${FONT_UI}( [0-9.]+)?$/!s|^gtk-font-name=.*|gtk-font-name=${FONT_UI}|" "$gtk_conf"
    else
        sed -i "/^\[Settings\]/a gtk-font-name=${FONT_UI}" "$gtk_conf"
    fi
done

FONTCONFIG_USER="${XDG_CONFIG_HOME:-$HOME/.config}/fontconfig/conf.d/99-aspire-fonts.conf"
mkdir -p "$(dirname "$FONTCONFIG_USER")" || exit 1
cat > "$FONTCONFIG_USER" << FCEOF
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <match target="pattern">
    <test qual="first" name="family" compare="eq"><string>sans-serif</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>${FONT_UI}</string></edit>
  </match>
  <match target="pattern">
    <test qual="first" name="family" compare="eq"><string>monospace</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>${FONT_MONO}</string></edit>
  </match>
  <match target="pattern">
    <test qual="first" name="family" compare="eq"><string>Aspire UI</string></test>
    <edit name="family" mode="assign" binding="strong"><string>${FONT_UI}</string></edit>
  </match>
  <match target="pattern">
    <test qual="first" name="family" compare="eq"><string>JetBrainsMono Nerd Font</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>${FONT_UI}</string></edit>
  </match>
</fontconfig>
FCEOF
pkill -u "$UID" -SIGUSR2 -x waybar 2>/dev/null

notify-send "Fuente actualizada" "${familia} (Mono + Propo)" 2>/dev/null
exit 0
