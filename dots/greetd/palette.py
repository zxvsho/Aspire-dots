"""Publish the active Aspire colors and read them as data in the greeter."""

import json
import os
from pathlib import Path
import re
import stat
import tempfile


PUBLISHED = Path("/var/cache/aspire-greeter-palette/colors.json")
COLOR_NAMES = ("background", "foreground", "selected", "selectedtext", "active")
HEX = re.compile(r"#[0-9a-fA-F]{6}")


def read_regular(path, limit, flags=0):
    flags |= os.O_RDONLY | os.O_NONBLOCK | os.O_NOCTTY
    with os.fdopen(os.open(path, flags), "rb") as stream:
        if stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
            data = stream.read(limit + 1)
            if len(data) <= limit:
                return data.decode("utf-8")
    raise ValueError("Archivo de paleta inválido")


def active_palette():
    directory = Path.home() / ".config/theme-engine"
    for path in (directory / "current/colors.rasi", directory / "colors.rasi"):
        try:
            text = read_regular(path, 16384)
        except (OSError, ValueError):
            continue
        colors = dict(re.findall(
            r"^\s*([\w-]+):\s*(#[0-9a-fA-F]{6})(?:[0-9a-fA-F]{2})?\s*;",
            text, re.MULTILINE,
        ))
        if all(name in colors for name in COLOR_NAMES):
            return {name: colors[name] for name in COLOR_NAMES}
    return None


def published_palette():
    try:
        colors = json.loads(read_regular(PUBLISHED, 1024, os.O_NOFOLLOW))
    except (OSError, ValueError):
        return None
    if isinstance(colors, dict) and all(
        isinstance(colors.get(name), str) and HEX.fullmatch(colors[name])
        for name in COLOR_NAMES
    ):
        return {name: colors[name] for name in COLOR_NAMES}
    return None


def publish():
    colors = active_palette()
    if colors is None:
        PUBLISHED.unlink(missing_ok=True)
        return
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=PUBLISHED.parent,
                                     delete=False) as stream:
        temporary = Path(stream.name)
        try:
            json.dump(colors, stream)
            stream.flush()
            temporary.chmod(0o644)
            temporary.replace(PUBLISHED)
        finally:
            temporary.unlink(missing_ok=True)


if __name__ == "__main__":
    publish()
