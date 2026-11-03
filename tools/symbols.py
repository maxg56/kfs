#!/usr/bin/env python3
"""Builds the Kernel's Symbol table from a linked Kernel ELF (ADR 0008).

usage: symbols.py <kernel elf> <table.bin>

Reads `nm --defined-only -n` (the NM environment variable names the tool), keeps the
text symbols, demangles their Rust names and writes, little-endian:

    u32 count; u32 address[count] (sorted); u32 name_offset[count + 1]; the names, concatenated

Name i is names[name_offset[i]:name_offset[i + 1]]. The linker symbol `kernel_text_end`
is kept with an empty name: it ends the last function. The file is left alone when its
content wouldn't change, so make doesn't relink for nothing. Standard library only (ADR 0002).
"""
import os
import struct
import subprocess
import sys
from pathlib import Path

from demangle import demangle

END_SYMBOL = "kernel_text_end"


def symbols(nm_output):
    """(address, name) pairs: one per address, ascending, ASCII names."""
    table = {}
    for line in nm_output.splitlines():
        fields = line.split()
        if len(fields) != 3 or fields[1] not in "tT":
            continue
        name = "" if fields[2] == END_SYMBOL else demangle(fields[2])
        table.setdefault(int(fields[0], 16), name.encode("ascii", "replace").decode())
    return sorted(table.items())


def encode(entries):
    names = [name.encode() for _, name in entries]
    offsets = [0]
    for name in names:
        offsets.append(offsets[-1] + len(name))
    n = len(entries)
    return struct.pack(f"<{2 * n + 2}I", n, *(a for a, _ in entries), *offsets) + b"".join(names)


def main(elf, out):
    nm = subprocess.run([os.environ.get("NM", "nm"), "--defined-only", "-n", elf],
                        check=True, capture_output=True, text=True).stdout
    data = encode(symbols(nm))
    out = Path(out)
    if not out.exists() or out.read_bytes() != data:
        out.write_bytes(data)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
