#!/usr/bin/env python3
"""Manual-test checklist, driven automatically: boots the ISO in QEMU, types each
step's keys through the QEMU monitor, and saves a screenshot per step.

Usage: tools/checklist.py [ISO] [OUT_DIR]   (defaults: kfs.iso, build/checklist)
Then look at each OUT_DIR/NN-name.png against the expectation printed for it.
The hardware cursor blinks, so a screenshot may catch it switched off.

A panic can't be typed; `make test` covers it (see kernel/src/panic.rs).
"""
import os
import socket
import subprocess
import sys
import tempfile
import time

ISO = sys.argv[1] if len(sys.argv) > 1 else "kfs.iso"
OUT = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else "build/checklist")

# Keys QEMU's `sendkey` names differently from the character they type.
KEY_NAMES = {" ": "spc", "-": "minus", "_": "shift-minus", "!": "shift-1", "[": "bracket_left",
             "{": "shift-bracket_left", ";": "semicolon", ":": "shift-semicolon"}


class Monitor:
    def __init__(self, path):
        for _ in range(50):  # QEMU creates the socket shortly after starting
            try:
                self.sock = socket.socket(socket.AF_UNIX)
                self.sock.connect(path)
                return
            except (FileNotFoundError, ConnectionRefusedError):
                time.sleep(0.1)
        sys.exit("checklist: cannot reach the QEMU monitor")

    def send(self, command, pause=0.03):
        self.sock.sendall((command + "\n").encode())
        time.sleep(pause)

    def keys(self, *names):
        for name in names:
            self.send("sendkey " + name)

    def type(self, text):
        for c in text:
            self.keys(KEY_NAMES.get(c, "shift-" + c.lower() if c.isupper() else c))

    def screenshot(self, path):
        time.sleep(0.4)  # let the Kernel echo what was just typed
        self.send(f"screendump {path} -f png", 0.5)


def steps(m):
    """Each step acts, then yields (name, what its screenshot must show)."""
    yield "boot", ('"42" in large letters, one colour per line (light red, yellow, light green, light cyan, '
                   'light blue, light magenta, white, light grey); below, 16 solid background swatches from black '
                   'to white, the bright ones not blinking; the underline cursor on the next line')
    m.type("a A 1 ! - _ [ { ; :"); m.keys("ret")
    m.type("ab"); m.keys("backspace", "ret", "backspace")
    yield "keys", '"a A 1 ! - _ [ { ; :", then "a" (the Backspace after Enter did nothing)'
    m.type("x" * 80); m.keys("backspace"); m.type("y"); m.keys("ret", "backspace"); m.type("z"); m.keys("ret")
    yield "wrap", '79 "x" then "y" on one line, "z" on the next: no blank line, no Backspace across Enter'
    for i in range(30):
        m.type(f"l{i:02d}"); m.keys("ret")
    yield "scroll", '"l29" on the second-to-last row; the newest (empty) line at the bottom'
    m.keys("pgup")
    yield "pgup", 'the top of the "42" banner back on the top row (only 20 lines to go up), no cursor'
    m.keys("pgdn")
    yield "pgdn", "same as scroll"
    m.keys("pgup"); m.type("q")
    yield "snap", '"q" typed on the bottom row: typing returned the view to the newest line'
    m.keys("ret")
    for i in range(130):
        m.type(f"n{i:03d}"); m.keys("ret")
    for _ in range(6):
        m.keys("pgup")
    yield "limit", '"n006" on the top row: 131 lines, 125 kept, the view stops 100 lines up'
    m.keys("f2")
    yield "f2", "Terminal 2: empty, cursor top left"
    m.type("deux"); m.keys("f1")
    yield "f1-back", 'Terminal 1 as left: still scrolled up, "n006" on top'
    m.keys("f5", "f1")
    yield "f5-f1", "unchanged: F5 doesn't exist, F1 is already active"
    m.keys("f2")
    yield "f2-again", 'Terminal 2 kept "deux"'
    m.keys("f12")
    yield "f12", ('"ESP 0x... EBP 0x... stack 0x...-0x..., N bytes used", then rows "0x...: " of four 8-digit hex '
                  'words, addresses 16 bytes apart, "--------" for words below ESP; "<- EBP" on the row holding EBP '
                  'if it is among them; then "... N more rows up to 0x..." (or a last row ending with 2badb002 and '
                  'the Multiboot info address, kmain\'s arguments); then "#0 ret=0x... ebp=0x..." lines numbered '
                  'from 0, EBPs increasing, the last one being kmain\'s frame, its ebp a few words below the top')


def main():
    os.makedirs(OUT, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        sock = os.path.join(tmp, "monitor.sock")
        qemu = subprocess.Popen(["qemu-system-i386", "-cdrom", ISO, "-display", "none",
                                 "-monitor", f"unix:{sock},server,nowait"])
        try:
            m = Monitor(sock)
            time.sleep(3)  # GRUB, then the Kernel prints "42"
            for n, (name, expect) in enumerate(steps(m), 1):
                path = os.path.join(OUT, f"{n:02d}-{name}.png")
                m.screenshot(path)
                print(f"{path}\n    expect: {expect}")
        finally:
            qemu.kill()


if __name__ == "__main__":
    main()
