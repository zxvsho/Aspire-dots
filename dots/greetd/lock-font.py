"""Add the Aspire lock to an otherwise unchanged default8x16 console font."""

import gzip
import struct
import sys
from pathlib import Path


source, destination = map(Path, sys.argv[1:])
font = bytearray(gzip.decompress(source.read_bytes()))
magic, _, header, flags, count, size, height, width = struct.unpack_from("<8I", font)
if (magic, flags, count, size, height, width) != (0x864AB572, 1, 256, 16, 16, 8):
    raise SystemExit("Se necesita la fuente PSF2 default8x16 de kbd.")

table_offset = header + count * size
entries = font[table_offset:].split(b"\xff")
punctuation_space = "\u2008".encode()
if len(entries) != count + 1 or entries[0] != punctuation_space or punctuation_space not in entries[32]:
    raise SystemExit("No se encontró el espacio duplicado donde se añade el candado.")

# Monochrome 8×16 rasterization of the filled Nerd Font lock used in Kitty.
# The duplicate space is still available from slot 32.
font[header:header + size] = bytes.fromhex("00 00 00 18 3c 66 66 ff ff ff ff ff ff 00 00 00")
entries[0] = "\ue000".encode()
font[table_offset:] = b"\xff".join(entries)
destination.write_bytes(font)
