#!/usr/bin/env python3
"""Manual-test checklist, driven automatically: boots the ISO in QEMU, types each
step's keys through the QEMU monitor, and saves a screenshot per step.

Usage: tools/checklist.py [ISO] [OUT_DIR]   (defaults: kfs.iso, build/checklist)
Then look at each OUT_DIR/NN-name.png against the expectation printed for it.
The hardware cursor blinks, so a screenshot may catch it switched off.
"""
import os
import re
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

    def query(self, command, pause=0.5):
        """Sends a monitor command and returns what QEMU printed in reply."""
        self.sock.settimeout(0.2)
        try:
            while self.sock.recv(65536):  # drop the banner and the echoes of earlier commands
                pass
        except socket.timeout:
            pass
        self.send(command, pause)
        reply = b""
        try:
            while chunk := self.sock.recv(65536):
                reply += chunk
        except socket.timeout:
            pass
        return reply.decode(errors="replace")

    def cleared_registers(self):
        """The general registers `info registers` shows that are not 0, as name -> value."""
        shown = dict(re.findall(r"\b(E(?:AX|BX|CX|DX|SI|DI|BP))=([0-9a-f]{8})", self.query("info registers")))
        if len(shown) != 7:
            sys.exit("checklist: no registers in the monitor's reply")
        return {name: value for name, value in shown.items() if int(value, 16) != 0}

    def keys(self, *names):
        for name in names:
            self.send("sendkey " + name)

    def type(self, text):
        for c in text:
            self.keys(KEY_NAMES.get(c, "shift-" + c.lower() if c.isupper() else c))

    def screenshot(self, path):
        time.sleep(0.4)  # let the Kernel echo what was just typed
        self.send(f"screendump {path} -f png", 0.5)


def registers_are_zero(m, what):
    """The expectation of a step that checks EAX to EDI and EBP over the monitor, failing the run if not."""
    left = m.cleared_registers()
    if left:
        sys.exit(f"checklist: after {what}, not zero: " + ", ".join(f"{k}={v}" for k, v in left.items()))
    return f"after {what}, `info registers` shows EAX, EBX, ECX, EDX, ESI, EDI and EBP at 0 (checked: ok); the screen is as before"


def interrupts_are_on(m):
    """The expectation of the step that checks EFLAGS.IF over the monitor, failing the run if it is clear."""
    regs = m.query("info registers")
    found = re.search(r"\bEFL=([0-9a-f]{8})", regs)
    if not found:
        sys.exit("checklist: no EFLAGS in the monitor's reply")
    if not int(found.group(1), 16) & 1 << 9:
        sys.exit(f"checklist: EFLAGS.IF is clear at the prompt (EFL={found.group(1)})")
    # The kmain loop waits with `hlt` for IRQ1, so an idle Kernel is halted, not polling.
    if "HLT=1" not in regs:
        sys.exit("checklist: the CPU is not halted at the prompt: the kmain loop should wait with hlt")
    return "at the prompt, `info registers` shows EFLAGS.IF set and the CPU halted, HLT=1 (checked: ok); the screen is as before, and the keys that follow still reach the Shell"


def steps(m):
    yield "boot", ('"42" in large letters, one colour per line (light red, yellow, light green, light cyan, '
                   'light blue, light magenta, white, light grey); below, 16 solid background swatches from black '
                   'to white, the bright ones not blinking; then "kfs> " with the underline cursor after it')
    yield "interrupts-on", interrupts_are_on(m)
    m.type("a A 1 ! - _ [ { ; :"); m.keys("ret")
    m.type("ab"); m.keys("backspace", "ret", "backspace")
    yield "keys", ('"kfs> a A 1 ! - _ [ { ; :", "unknown command: a", "kfs> a", "unknown command: a", then "kfs> " '
                   '(the Backspace after Enter did not erase the prompt)')
    m.type("x" * 80); m.keys("backspace"); m.type("y"); m.keys("ret", "backspace"); m.type("z"); m.keys("ret")
    yield "wrap", ('"kfs> ", 73 "x" and "y" filling the row but its last column (the last 6 "x" were ignored), '
                   '"unknown command: x...xy" over the next two, then "kfs> z", "unknown command: z" and "kfs> ": '
                   'no blank line')
    for i in range(7):  # two lines each, just enough to push the banner off the top
        m.type(f"l{i:02d}"); m.keys("ret")
    yield "scroll", '"unknown command: l06" on the second-to-last row; "kfs> " on the bottom one'
    m.keys("pgup")
    yield "pgup", 'the top of the "42" banner back on the top row (fewer than 24 lines to go up), no cursor'
    m.keys("pgdn")
    yield "pgdn", "same as scroll"
    m.keys("pgup"); m.type("q")
    yield "snap", '"kfs> q" on the bottom row: typing returned the view to the newest line'
    m.keys("ret")
    for i in range(65):
        m.type(f"n{i:03d}"); m.keys("ret")
    for _ in range(6):
        m.keys("pgup")
    yield "limit", '"kfs> n003" on the top row: 125 lines kept, the view stops 100 lines up'
    m.keys("f2")
    yield "f2", 'Terminal 2: "kfs> " top left, the cursor after it'
    m.type("deux"); m.keys("f1")
    yield "f1-back", 'Terminal 1 as left: still scrolled up, "kfs> n003" on top'
    m.keys("f5", "f1")
    yield "f5-f1", "unchanged: F5 doesn't exist, F1 is already active"
    m.keys("f2")
    yield "f2-again", 'Terminal 2 kept "kfs> deux"'
    m.keys("f12")
    yield "f12", ('on the line after "kfs> deux", "ESP 0x... EBP 0x... stack 0x...-0x..., N bytes used", then rows "0x...: " of four 8-digit hex '
                  'words, addresses 16 bytes apart, "--------" for words below ESP; "<- EBP" on the row holding EBP '
                  'if it is among them; then "... N more rows up to 0x..." (or a last row ending with 2badb002 and '
                  'the Multiboot info address, kmain\'s arguments); then "#0 ret=0x... ebp=0x... name+0x..." lines numbered '
                  'from 0, EBPs increasing, each with the function it returns into ("kernel::input::dispatch+0x90", '
                  'a long name shows its end after "..", never wrapping), kmain\'s frame named "kmain+0x..." and, after it, "higher_half+0x..."; then '
                  '"kfs> deux" again, the pending line kept')
    m.keys("f3"); m.type("help"); m.keys("ret")
    yield "help", ('Terminal 3: "kfs> help", then one line per command with what it does (help, clear, echo, '
                   'color, layout, read, reboot, halt, stack, gdt, idt, irq, int, signal, panic, mem, page, heap, dump), then "kfs> "')
    m.type("clear"); m.keys("ret")
    yield "clear", 'Terminal 3 blank but for "kfs> " on the top row'
    m.type("stack"); m.keys("ret")
    yield "stack", ('"kfs> stack", then a dump and trace like F12\'s, the frames named as in F12\'s, '
                    'ending with kmain and higher_half; then "kfs> "')
    m.type("gdt"); m.keys("ret")
    yield "gdt", ('"kfs> gdt", then "GDTR base=0x00000800 limit=0x0037" and 7 lines: "0 0x00 ... absent ---", '
                  '"1 0x08 base=0x00000000 limit=0xfffff G=4K DPL=0 code r-x", 0x10 and 0x18 "DPL=0 data rw-", '
                  '0x23 "DPL=3 code r-x", 0x2b and 0x33 "DPL=3 data rw-"; then "kfs> "')
    m.type("help gdt"); m.keys("ret")
    yield "help-gdt", '"kfs> help gdt", "usage: gdt [index]", then gdt\'s help line; then "kfs> "'
    m.type("gdt 4"); m.keys("ret")
    yield "gdt-4", ('"kfs> gdt 4", "GDTR base=0x00000800 limit=0x0037", then only '
                    '"4 0x23 base=0x00000000 limit=0xfffff G=4K DPL=3 code r-x"; then "kfs> "')
    m.type("idt"); m.keys("ret")
    yield "idt", ('"kfs> idt", then "IDTR base=0xc0... limit=0x07ff" and one line per present gate, at most 17: '
                  '"0 #DE 0xc0... interrupt_stub_0+0x0 sel=0x08 interrupt DPL=0", the Exceptions by mnemonic '
                  '("#PF", "#GP"...; `idt 14` gives "#PF page fault"); then "... N more gates" (the IRQs and the syscalls '
                  'among them) and "N absent gates"; then "kfs> "')
    m.type("idt 33"); m.keys("ret")
    yield "idt-33", ('"kfs> idt 33", the IDTR line, then only "33 IRQ1 0xc0... ... sel=0x08 interrupt DPL=0"; '
                     'then "kfs> "')
    m.type("irq"); m.keys("ret")
    yield "irq", ('"kfs> irq", then 16 lines: IRQ0 (the PIT) and IRQ1 (the keyboard) "unmasked callback=yes" with a '
                  'count above 0, IRQ2 (the cascade) "unmasked callback=no count=0", every other IRQ '
                  '"masked callback=no count=0"; then "kfs> "')
    m.type("idt 0x80"); m.keys("ret")
    yield "idt-syscall", ('"kfs> idt 0x80", the IDTR line, then only "128 syscall 0xc0... interrupt_stub_syscall+0x0 '
                          'sel=0x08 interrupt DPL=3"; then "kfs> "')
    m.type("int 5"); m.keys("ret")
    yield "int-usage", '"kfs> int 5", "usage: int <0|3|4|6|13>"; then "kfs> "'
    m.type("signal in 100 1"); m.keys("ret"); m.type("ec")  # typed before the Signal comes, 1 s later
    time.sleep(1.5)
    yield "signal-in", ('"kfs> signal in 100 1", "User(1) in 100 Ticks", then "kfs> ec" (the half-typed line, left where it was), '
                        'then, about a second after Enter, "signal received: User(1)" on a line of its own and '
                        '"kfs> ec" again below it, the cursor after "ec": the line being typed is kept')
    m.keys("backspace", "backspace")
    m.type("mem"); m.keys("ret")
    yield "mem", ('"kfs> mem", one line per Multiboot region "0x00000000-0x0009fc00 type 1 usable" (start, end, type), '
                  'the ones of type 2 "reserved"; then "Frames: N total, N used, N free"; then "kfs> "')
    m.type("page 0xb8000"); m.keys("ret")
    m.type("page 0x200000"); m.keys("ret")
    yield "page", ('"0x000b8000 (identity): phys 0x000b8000 PW-AD" (flags P W U A D, "-" for a clear one), then '
                   '"0x00200000 (guard): not mapped"; then "kfs> "')
    m.type("heap"); m.keys("ret")
    yield "heap", ('"kfs> heap", nothing is allocated yet, so no block: only "heap never grew"; (a block shows as "0xc0... size used|free", then "heap end 0xc0...", '
                   'and "... N more blocks" if too many); then "kfs> "')
    m.type("heap v"); m.keys("ret")
    yield "heap-v", '"kfs> heap v": the same for the virtual heap, "heap never grew"; then "kfs> "'
    m.type("dump 0xb8000 40"); m.keys("ret")
    m.type("dump 0x200000"); m.keys("ret")
    yield "dump", ('"0x000b8000:" then 16 hex bytes and 16 ASCII characters (the Terminal\'s cells: character, '
                   'colour), 3 lines, the last with 8 bytes and padding; then "dump: 0x00200000+128 is not mapped"; '
                   'then "kfs> "; no page fault')
    m.type("dump"); m.keys("ret")
    yield "dump-usage", '"kfs> dump", "usage: dump <addr> [len]"; then "kfs> "'
    m.type("layout"); m.keys("ret"); m.type("layout fr"); m.keys("ret")
    yield "layout", '"kfs> layout", "layout: us", then "kfs> layout fr", "layout: fr"; then "kfs> "'
    # The keys below are sent by their QEMU (US) names: the AZERTY layout turns them into other characters.
    m.type("echo "); m.keys("q", "w", "e", "r", "t", "y", "ret")
    yield "layout-azerty", '"kfs> echo azerty" (the keys q w e r t y), then "azerty"; then "kfs> "'
    m.type("echo "); m.keys("1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "spc")
    m.keys(*[f"shift-{n}" for n in "1234567890"], "spc", "semicolon", "comma", "shift-m", "less", "shift-less", "ret")
    yield "layout-digits", ('"kfs> echo &\"\'(-_ 1234567890 m;?<>" then the same text on the next line: the digits row gives '
                            '& \" \' ( - _ without Shift (the keys for é è ç à show nothing: the line editor takes only '
                            'printable ASCII), the digits with Shift, then "m;?" (QEMU keys semicolon, '
                            'comma, Shift-m), "<" and ">" from the 102nd key (QEMU "less"); then "kfs> "')
    m.type("echo "); m.keys("alt_r-0", "alt_r-3", "alt_r-4", "alt_r-5", "alt_r-6", "alt_r-7", "alt_r-8", "alt_r-9", "alt_r-minus", "ret")
    yield "layout-altgr", ('"kfs> echo @#{[|`\\^]" then the same text on the next line: AltGr with 0 3 4 5 6 7 8 9 and the '
                           'key right of 0 gives @ # { [ | ` \\ ^ ]; then "kfs> "')
    m.keys("l", "q", "y", "o", "u", "t", "spc", "u", "s", "ret")  # "layout us", typed with the AZERTY keys of its letters
    yield "layout-us", '"kfs> layout us", "layout: us" (the a of layout was the q key); then "kfs> "'
    m.type("echo qwerty"); m.keys("ret")
    yield "layout-us-keys", '"kfs> echo qwerty", then "qwerty": QWERTY is back; then "kfs> "'
    m.type("echo a  b"); m.keys("ret")
    yield "echo", '"kfs> echo a  b" (two spaces), then "a b" (one space); then "kfs> "'
    m.type("read"); m.keys("ret"); m.type("abx"); m.keys("backspace"); m.type("c"); m.keys("left", "left"); m.type("Z")
    yield "read-typing", ('Terminal 3: "kfs> read" then, on the next row, "read> aZbc" with the cursor under the "b": '
                          'the line is edited as in the Shell, and the Shell\'s own prompt is not shown meanwhile')
    m.keys("f2"); m.type("zz")
    yield "read-away", ('Terminal 2: "kfs> deux" as before, nothing of "read> " or "zz": the line being read '
                        'is not drawn over another Terminal\'s input')
    m.keys("f3")
    yield "read-back", 'Terminal 3: "read> aZbc" again, the cursor under the "b"'
    m.keys("f12")
    yield "read-f12", ('the stack dump and trace under "read> aZbc", then "read> aZbc" again on a fresh last row, '
                       'the cursor under the "b"')
    m.keys("ret")
    yield "read-line", '"you typed: aZbc" under the last "read> aZbc", then "kfs> " with the cursor after it'
    m.keys("up")
    yield "read-history", '"kfs> read" on the last row: the history holds the command, not what was read'
    m.keys("ret", "ret")
    yield "read-empty", 'a second "read> ", then "you typed: " with nothing after it, then "kfs> "'
    m.type("signal in 200 1"); m.keys("ret"); m.type("read"); m.keys("ret"); m.type("ab")  # waiting in `read` when it comes
    time.sleep(2.5)
    yield "read-signal", ('"kfs> read", "read> ab" (left where it was), then "signal received: User(1)" and "read> ab" '
                          'again below it, the cursor after it: no "kfs> " meanwhile')
    m.keys("ret")
    yield "read-signal-line", '"you typed: ab" under the second "read> ab"; then "kfs> "'
    m.type("color yellow blue"); m.keys("ret"); m.type("echo hi"); m.keys("ret")
    yield "color", ('"kfs> color yellow blue" in light grey on black; then "kfs> echo hi", "hi" and "kfs> " in '
                    'yellow on blue, each row blue to its end (the input row is rewritten in the new colours)')
    m.keys("f4"); m.type("hlp"); m.keys("left", "left"); m.type("e")
    yield "edit", 'Terminal 4: "kfs> help", the cursor under the "l"'
    m.keys("ret"); m.type("gdt"); m.keys("ret"); m.type("dr"); m.keys("up", "up")
    yield "up", 'after the help and gdt output, "kfs> help" on the last line: two Up recalled the older command'
    m.keys("down", "down")
    yield "down", '"kfs> dr" on the last line, the cursor after it: the line being typed is back'
    m.keys("backspace", "backspace"); m.type("hel"); m.keys("tab")
    yield "tab", '"kfs> help " on the last line, the cursor after the space'
    m.keys(*["backspace"] * 5); m.type("h"); m.keys("tab")
    yield "tab-list", '"kfs> h", then "help  halt  heap" on the next row, then "kfs> h" again, the cursor after the "h"'
    m.keys("backspace"); m.type("reboot"); m.keys("ret")
    time.sleep(3)  # the machine restarts: BIOS, GRUB, then the Kernel
    yield "reboot", "same as boot: the Kernel booted again"
    m.type("halt"); m.keys("ret"); m.type("x")
    yield "halt", '"kfs> halt" under the banner and nothing after it: the "x" typed next never shows'
    yield "halt-registers", registers_are_zero(m, "halt")
    m.send("system_reset"); time.sleep(3)
    m.type("panic warn"); m.keys("ret")
    yield "panic-warn", ('under the banner, "kfs> panic warn", then "kernel error: requested from the Shell" in '
                         'yellow, then "kfs> " in light grey')
    m.type("int 3"); m.keys("ret")
    yield "int-3", ('"kfs> int 3", then "kernel error: #BP breakpoint at 0xc0..." in yellow, then "kfs> " in '
                    'light grey: the Shell carried on')
    m.type("panic"); m.keys("ret"); m.type("x")
    yield "panic", ('"kfs> panic", then "kernel panic: requested from the Shell at src/shell/commands/debug/mod.rs:..." '
                    'in red; three light grey rows "EAX=... EBX=... ECX=... EDX=... ESI=... EDI=...", '
                    '"ESP=... EBP=... EIP=-------- EFLAGS=...", "CR0=... CR2=... CR3=..." (8 hex digits each, '
                    'CR0 odd: protected mode); then "#0 ret=0x... ebp=0x... name+0x..." lines, EBPs increasing, the first ones "__rustc::rust_begin_unwind", "core::panicking::panic_fmt", "kernel::shell::commands::debug::panic"; nothing after: the '
                    '"x" typed next never shows')
    yield "panic-registers", registers_are_zero(m, "panic")
    m.send("system_reset"); time.sleep(3)
    m.type("int 0"); m.keys("ret"); m.type("x")
    yield "int-0", ('"kfs> int 0", then "kernel panic: #DE divide error" in red; the registers (EIP a real address, '
                    'in the Shell\'s `int` code), then "#0 ret=0x... ebp=0x... name+0x..." lines; nothing after: the '
                    '"x" typed next never shows')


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
