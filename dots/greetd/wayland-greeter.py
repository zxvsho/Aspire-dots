"""aspire-greeter login, with one Wayland layer surface per output."""

import json
import math
import os
from pathlib import Path
import pwd
import shlex
import socket
import struct
import subprocess
import sys
from threading import Thread
from time import monotonic

import gi
from palette import active_palette, published_palette

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gdk, GLib, Gtk, Gtk4LayerShell as Layer, Pango


ASSETS = Path(__file__).resolve().parent
CACHE = Path("/var/cache/aspire-greeter/lastuser")
CARET_INTERVAL_MS = 800
LOGO_COLORS = tuple(
    tuple(int(rgb[index:index + 2], 16) * 257 for index in (0, 2, 4))
    for rgb in ("8cbfb8", "a3ccc6", "c2d6ba", "dedab2",
                "f6dcac", "f8c793", "fbb986", "faa968")
)
DEFAULT_PALETTE = {
    "background": "#00172e", "foreground": "#f6dcac", "selected": "#faa968",
    "selectedtext": "#00172e", "active": "#8cbfb8",
}
ACTIONS = ("F2 Usuario", "F3 Sesión", "F5 Comando", "F9 Apagar",
           "F10 Reiniciar", "F12 Energía")
KEYS = (Gdk.KEY_F2, Gdk.KEY_F3, Gdk.KEY_F5, Gdk.KEY_F9, Gdk.KEY_F10, Gdk.KEY_F12)


def rgb(color):
    return tuple(int(color[index:index + 2], 16) for index in (1, 3, 5))


class Greetd:
    def __init__(self, mock):
        self.mock = mock
        self.stream = None

    def call(self, kind, **body):
        if self.mock:
            if kind == "create_session":
                return {"type": "auth_message", "auth_message_type": "secret",
                        "auth_message": "Password:"}
            return {"type": "success"}

        try:
            if self.stream is None:
                self.stream = socket.socket(socket.AF_UNIX)
                self.stream.settimeout(30)
                self.stream.connect(os.environ["GREETD_SOCK"])
            payload = json.dumps({"type": kind, **body}).encode()
            self.stream.sendall(struct.pack("=I", len(payload)) + payload)
            size, = struct.unpack("=I", self.read(4))
            if size > 1024 * 1024:
                raise ValueError("greetd response too large")
            reply = json.loads(self.read(size))
            if not isinstance(reply, dict):
                raise ValueError("invalid greetd response")
            return reply
        except (OSError, KeyError, ValueError):
            if self.stream is not None:
                self.stream.close()
                self.stream = None
            raise

    def read(self, size):
        buffer = bytearray()
        while len(buffer) < size:
            chunk = self.stream.recv(size - len(buffer))
            if not chunk:
                raise ConnectionError("greetd closed the connection")
            buffer.extend(chunk)
        return buffer


def session_choices():
    choices = {}
    for session_type, directory in (("wayland", "wayland-sessions"), ("x11", "xsessions")):
        for path in sorted(Path("/usr/share", directory).glob("*.desktop")):
            key = GLib.KeyFile()
            try:
                key.load_from_file(str(path), GLib.KeyFileFlags.NONE)
                name = key.get_locale_string("Desktop Entry", "Name", None)
                command = shlex.split(key.get_string("Desktop Entry", "Exec"))
            except (GLib.Error, ValueError):
                continue
            if not command:
                continue
            environment = [
                f"DESKTOP_SESSION={path.stem}", f"XDG_SESSION_DESKTOP={path.stem}",
                f"XDG_SESSION_TYPE={session_type}",
            ]
            try:
                desktops = key.get_string_list("Desktop Entry", "DesktopNames")
                environment.append("XDG_CURRENT_DESKTOP=" + ":".join(desktops))
            except GLib.Error:
                pass
            if session_type == "x11":
                command = ["startx", "/usr/bin/env", *command]
            choices[name] = (command, environment, path)
    return choices or {"Mango": (["mango"], ["XDG_SESSION_TYPE=wayland"], None)}


class View:
    def __init__(self, app, monitor):
        self.app = app
        self.window = Gtk.ApplicationWindow(application=app, title="aspire-greeter")
        Layer.init_for_window(self.window)
        Layer.set_namespace(self.window, "aspire-greeter")
        Layer.set_monitor(self.window, monitor)
        Layer.set_layer(self.window, Layer.Layer.OVERLAY)
        for edge in (Layer.Edge.TOP, Layer.Edge.BOTTOM, Layer.Edge.LEFT, Layer.Edge.RIGHT):
            Layer.set_anchor(self.window, edge, True)
        Layer.set_exclusive_zone(self.window, -1)
        Layer.set_keyboard_mode(self.window, Layer.KeyboardMode.EXCLUSIVE)

        display = Gtk.Overlay()
        self.window.set_child(display)
        display.set_child(Gtk.Box())
        panel = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        panel.set_halign(Gtk.Align.CENTER)
        panel.set_valign(Gtk.Align.CENTER)
        display.add_overlay(panel)

        width = monitor.get_geometry().width
        self.logo_size = min(28, max(6, (width - 32) // 34))
        self.logo = Gtk.Label(label=app.logo_text)
        panel.append(self.logo)

        self.entry = Gtk.Entry(buffer=app.buffer)
        self.entry.connect("activate", lambda entry: app.submit())
        self.entry.set_invisible_char("•")
        self.entry.set_width_chars(22)
        self.entry.set_max_width_chars(27)
        prompt = Gtk.Box(spacing=10)
        prompt.add_css_class("prompt")
        prompt.set_halign(Gtk.Align.CENTER)
        self.lock = Gtk.Label()
        self.lock.set_markup('<span font_family="JetBrainsMonoNL Nerd Font" size="large">\uf023</span>')
        prompt.append(self.lock)
        overlay = Gtk.Overlay(child=self.entry)
        self.text = self.entry.get_delegate()
        self.caret = Gtk.DrawingArea(can_target=False)
        self.caret.set_draw_func(self.draw_caret)
        overlay.add_overlay(self.caret)
        self.text.connect("notify::cursor-position", lambda *_: app.restart_caret())
        prompt.append(overlay)
        self.prompt = prompt
        panel.append(prompt)

        self.message = Gtk.Label(wrap=True, max_width_chars=55)
        panel.append(self.message)
        self.choices = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        self.choices.set_halign(Gtk.Align.CENTER)
        self.choices.add_css_class("choices")
        panel.append(self.choices)

        footer = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE)
        footer.set_max_children_per_line(len(ACTIONS))
        footer.set_halign(Gtk.Align.CENTER)
        footer.set_valign(Gtk.Align.END)
        footer.set_margin_bottom(15)
        footer.add_css_class("status")
        for action, key in zip(ACTIONS, KEYS, strict=True):
            code, label = action.split(" ", 1)
            caption = Gtk.Label()
            caption.set_markup(f'<span foreground="{app.palette["selected"]}">{code}</span> {label}')
            button = Gtk.Button(child=caption, focus_on_click=False)
            button.connect("clicked", lambda button, key=key: app.key(key))
            footer.insert(button, -1)
        display.add_overlay(footer)

        controls = Gtk.EventControllerKey()
        controls.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        controls.connect("key-pressed", lambda ctl, key, code, state: app.key(key, state))
        self.window.add_controller(controls)
        self.menu = None

    def draw_caret(self, _area, cr, _width, _height):
        if not self.app.caret_visible or not self.entry.get_editable():
            return
        rect, _ = self.text.compute_cursor_extents(self.text.get_position())
        point = self.text.translate_coordinates(self.caret, rect.get_x(), rect.get_y())
        if point is None:
            return
        x, y = point[-2:]
        cr.set_source_rgb(*self.app.caret_color)
        cr.rectangle(round(x), round(y + rect.get_height()) - 2, 8, 2)
        cr.fill()

    def color_logo(self, colors):
        attributes = colors.copy()
        attributes.insert(Pango.attr_family_new("monospace"))
        attributes.insert(Pango.attr_size_new(self.logo_size * Pango.SCALE))
        self.logo.set_attributes(attributes)

    def refresh(self):
        app = self.app
        command = app.menu == "command"
        list_menu = app.menu is not None and not command
        self.prompt.set_visible(not list_menu)
        self.entry.set_visibility(command or not app.secret)
        self.entry.set_sensitive(not app.busy and (bool(app.user) or command))
        self.entry.set_editable(not app.busy and (app.ready or command))
        self.lock.set_visible(not command and app.secret)
        self.message.set_text(app.message or ("Comando de sesión · Enter: elegir · Esc: volver"
                                               if command else app.prompt))
        if self.menu != app.menu:
            self.menu = app.menu
            while child := self.choices.get_first_child():
                self.choices.remove(child)
            for label, callback in app.choices:
                button = Gtk.Button(label=label)
                button.connect("clicked", lambda _, callback=callback: callback())
                self.choices.append(button)
            if self.choices.get_first_child():
                self.choices.get_first_child().grab_focus()
        if not list_menu and self.entry.get_sensitive():
            self.entry.grab_focus()
        self.caret.queue_draw()


class Login(Gtk.Application):
    def __init__(self, mock):
        super().__init__(flags=0)
        self.mock = mock
        self.protocol = Greetd(mock)
        self.views = {}
        palette = active_palette() if mock else published_palette()
        self.palette = palette or DEFAULT_PALETTE
        self.caret_color = tuple(channel / 255 for channel in rgb(self.palette["foreground"]))
        self.logo_colors = LOGO_COLORS
        if palette:
            # active → foreground → selected: si active y selected coinciden
            # (habitual en varios temas), el tramo central evita un degradado
            # plano que haría invisible la animación.
            anchors = [rgb(palette[name]) for name in ("active", "foreground", "selected")]
            steps = len(LOGO_COLORS) - 1
            ramp = []
            for step in range(steps + 1):
                position = step / steps * (len(anchors) - 1)
                index = min(int(position), len(anchors) - 2)
                t = position - index
                low, high = anchors[index], anchors[index + 1]
                ramp.append(tuple(round((a + (b - a) * t) * 257)
                                 for a, b in zip(low, high, strict=True)))
            if len(set(ramp)) > 1:
                self.logo_colors = tuple(ramp)
        logo = ASSETS / "aspire-logo.txt"
        if not logo.is_file():
            logo = ASSETS.parent / "assets" / "aspire-logo.txt"
        lines = logo.read_text().splitlines()
        width = max(map(len, lines))
        self.logo_text = "\n".join(line.ljust(width) for line in lines)
        self.logo_cells = []
        span = width + 2 * len(lines)
        offset = 0
        for row, line in enumerate(self.logo_text.splitlines()):
            for col, char in enumerate(line):
                end = offset + len(char.encode())
                if char != " ":
                    self.logo_cells.append((offset, end, (col + 2 * row) / span))
                offset = end
            offset += 1  # Pango indices count UTF-8 bytes, including newlines.
        self.logo_start = monotonic()
        self.sessions = session_choices()
        self.command = ""
        try:
            remembered = CACHE.read_text().strip()
        except OSError:
            remembered = ""
        self.users = {entry.pw_name: entry.pw_gecos.split(",")[0] or entry.pw_name
                      for entry in pwd.getpwall()
                      if 1000 <= entry.pw_uid < 60000 and not entry.pw_shell.endswith(("nologin", "false"))}
        self.user = remembered if remembered in self.users else next(iter(self.users), "")
        self.session = self.remembered_session()
        self.buffer = Gtk.EntryBuffer()
        self.caret_visible = True
        self.caret_timer = 0
        self.buffer.connect("notify::text", lambda *_: self.restart_caret())
        self.busy = False
        self.ready = False
        self.secret = True
        self.authenticated = False
        self.success = False
        self.message = ""
        self.prompt = ""
        self.menu = None
        self.choices = []

    def do_activate(self):
        if not Layer.is_supported():
            self.quit()
            return
        self.monitors = Gdk.Display.get_default().get_monitors()
        css = Gtk.CssProvider()
        colors = "\n".join(f"@define-color login_{name} {value};"
                           for name, value in self.palette.items())
        css.load_from_string(colors + "\n" + (ASSETS / "wayland-greeter.css").read_text())
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), css, 800)
        self.monitors.connect("items-changed", lambda *_: self.sync_monitors())
        self.sync_monitors()
        GLib.timeout_add(50, self.animate_logo)
        if self.user:
            self.begin()
        else:
            self.message = "No hay usuarios locales disponibles."
            self.refresh()

    def sync_monitors(self):
        monitors = [self.monitors.get_item(i) for i in range(self.monitors.get_n_items())]
        for monitor in self.views.keys() - set(monitors):
            self.views.pop(monitor).window.destroy()
        for monitor in monitors:
            if monitor not in self.views:
                view = self.views[monitor] = View(self, monitor)
                view.window.present()
                view.refresh()
        self.animate_logo()

    def animate_logo(self):
        phase = (monotonic() - self.logo_start) / 13.5
        attributes = Pango.AttrList()
        for start, end, position in self.logo_cells:
            weight = 0.5 - 0.5 * math.cos((position + phase) * math.tau)
            index = min(len(self.logo_colors) - 1, int(weight * len(self.logo_colors)))
            attr = Pango.attr_foreground_new(*self.logo_colors[index])
            attr.start_index, attr.end_index = start, end
            attributes.insert(attr)
        for view in self.views.values():
            view.color_logo(attributes)
        return GLib.SOURCE_CONTINUE

    def refresh(self):
        for view in self.views.values():
            view.refresh()
        self.restart_caret()

    def redraw_carets(self):
        for view in self.views.values():
            view.caret.queue_draw()

    def restart_caret(self):
        if self.caret_timer:
            GLib.source_remove(self.caret_timer)
        self.caret_visible = True
        self.redraw_carets()
        self.caret_timer = GLib.timeout_add(CARET_INTERVAL_MS, self.blink_caret)

    def blink_caret(self):
        self.caret_visible = not self.caret_visible
        self.redraw_carets()
        return GLib.SOURCE_CONTINUE

    def remembered_session(self):
        try:
            path = CACHE.with_name(f"lastsession-path-{self.user}").read_text().strip()
        except OSError:
            path = ""
        for name, (_, _, desktop) in self.sessions.items():
            if desktop is not None and str(desktop) == path:
                return name
        return "Mango" if "Mango" in self.sessions else next(iter(self.sessions))

    def background(self, work, done):
        self.busy = True
        self.refresh()

        def run():
            try:
                result = work()
            except (OSError, KeyError, ValueError, subprocess.SubprocessError):
                result = {"type": "transport_error"}
            GLib.idle_add(complete, result)

        def complete(result):
            self.busy = False
            done(result)
            self.refresh()
            return GLib.SOURCE_REMOVE

        Thread(target=run, daemon=True).start()

    def begin(self):
        self.ready = False
        self.authenticated = False
        self.secret = True
        self.prompt = ""
        self.buffer.set_text("", 0)

        def start():
            # greetd 0.10 keeps the failed conversation until it is cancelled.
            # Cancel takes it out even if the PAM worker has already exited.
            self.protocol.call("cancel_session")
            return self.protocol.call("create_session", username=self.user)

        self.background(start, self.handle_auth)

    def handle_auth(self, reply, submitted=False):
        kind = reply.get("type")
        if kind == "success":
            self.authenticated = self.ready = True
            self.prompt = "Pulsa Enter para iniciar sesión."
            if submitted:
                self.start_session()
        elif kind == "auth_message":
            message = reply.get("auth_message", "").strip()
            form = reply.get("auth_message_type")
            if form in ("info", "error"):
                self.message = message
                self.background(lambda: self.protocol.call("post_auth_message_response", response=None),
                                lambda reply: self.handle_auth(reply, submitted))
            elif form in ("secret", "visible"):
                self.secret = form == "secret"
                caption = message.rstrip(":").lower()
                ordinary = caption in ("password", "contraseña") or caption.startswith(
                    ("password for ", "contraseña para "))
                self.prompt = "" if self.secret and ordinary else message
                self.ready = True
            else:
                self.auth_unavailable("Respuesta inesperada de greetd.")
        elif submitted and kind == "error" and reply.get("error_type") == "auth_error":
            self.message = "Autenticación rechazada. Vuelve a intentarlo."
            self.begin()
        else:
            self.auth_unavailable("No se pudo comunicar con greetd." if kind == "transport_error"
                                  else "No se pudo abrir el intento de autenticación.")

    def auth_unavailable(self, message):
        self.ready = self.authenticated = False
        self.secret = True
        self.prompt = ""
        self.message = f"{message} Pulsa Enter para reintentar."

    def submit(self):
        if self.busy:
            return
        if self.menu == "command":
            self.command = self.buffer.get_text().strip()
            self.close_menu()
            return
        if self.menu or not self.user:
            return
        self.message = ""
        if self.authenticated:
            self.start_session()
        elif not self.ready:
            self.begin()
        else:
            response = self.buffer.get_text()
            self.ready = False
            self.buffer.set_text("", 0)
            self.background(lambda: self.protocol.call("post_auth_message_response", response=response),
                            lambda reply: self.handle_auth(reply, submitted=True))

    def start_session(self):
        command, environment, desktop = self.sessions[self.session]
        if self.command:
            command = ["/bin/sh", "-c", self.command]
        # greetd 0.10 joins cmd with spaces and runs it through a shell.
        # Preserve argument boundaries, including the entire F5 command.
        command_line = shlex.join(command)

        def finished(reply):
            if reply.get("type") == "transport_error":
                self.auth_unavailable("No se pudo comunicar con greetd.")
                return
            if reply.get("type") != "success":
                self.message = "No se pudo iniciar la sesión."
                self.begin()
                return
            if not self.mock:
                try:
                    CACHE.write_text(self.user)
                    if desktop is not None and not self.command:
                        CACHE.with_name(f"lastsession-path-{self.user}").write_text(str(desktop))
                except OSError:
                    pass
            self.success = True
            self.quit()

        self.background(lambda: self.protocol.call("start_session", cmd=[command_line], env=environment),
                        finished)

    def close_menu(self):
        self.buffer.set_text("", 0)
        self.menu = None
        self.choices = []
        self.refresh()

    def choose_user(self, user):
        self.user = user
        self.session = self.remembered_session()
        self.command = ""
        self.message = ""
        self.close_menu()
        self.begin()

    def choose_session(self, session):
        self.session = session
        self.command = ""
        self.close_menu()

    def power(self, command):
        self.close_menu()
        if self.mock:
            self.message = f"Simulación: {command}"
            self.refresh()
        else:
            self.background(
                lambda: subprocess.run(["/usr/bin/systemctl", "--no-ask-password", command],
                                       check=True, timeout=10),
                lambda result: setattr(self, "message", "No se pudo ejecutar la acción de energía.")
                if isinstance(result, dict) else None,
            )

    def key(self, key, state=0):
        if self.busy:
            return key in KEYS or key == Gdk.KEY_Escape
        if self.menu == "command" and key == Gdk.KEY_u and state & Gdk.ModifierType.CONTROL_MASK:
            self.buffer.set_text("", 0)
            return True
        if not self.menu and not self.ready and key in (Gdk.KEY_Return, Gdk.KEY_KP_Enter):
            self.submit()
        elif key == Gdk.KEY_Escape:
            self.close_menu()
        elif key == Gdk.KEY_F2:
            self.show_menu("user", [(f"{label} ({user})", lambda user=user: self.choose_user(user))
                                    for user, label in self.users.items()])
        elif key == Gdk.KEY_F3:
            self.show_menu("session", [(name, lambda name=name: self.choose_session(name))
                                       for name in self.sessions])
        elif key == Gdk.KEY_F5:
            self.show_menu("command", [])
            command = self.command or shlex.join(self.sessions[self.session][0])
            self.buffer.set_text(command, -1)
            for view in self.views.values():
                view.entry.set_position(-1)
        elif key == Gdk.KEY_F9:
            self.power("poweroff")
        elif key == Gdk.KEY_F10:
            self.power("reboot")
        elif key == Gdk.KEY_F12:
            self.show_menu("power", [("Apagar", lambda: self.power("poweroff")),
                                     ("Reiniciar", lambda: self.power("reboot"))])
        else:
            return False
        return True

    def show_menu(self, menu, choices):
        self.buffer.set_text("", 0)
        self.message = ""
        self.menu = menu
        self.choices = choices
        self.refresh()


if __name__ == "__main__":
    app = Login(mock="--mock" in sys.argv[1:])
    app.run([])
    sys.exit(0 if app.success else 1)
