"""Demangles Rust v0 symbol names (`_R...`) for tools/symbols.py.

A name becomes its path, `core::fmt::write` or `<T as Trait>::method`, with generic
arguments dropped. Only what the Kernel's symbols use is read (ADR 0008): any other
construct leaves the name as it is.
"""
import re

BASE62 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
# Basic types by letter.
BASIC = dict(zip("abcdefhijlmnostuvxyzp", "i8 bool char f64 str f32 u8 isize usize i32 u32 i128 i16 "
                 "u128 u16 () ... i64 u64 ! _".split()))
NUMBER = re.compile(r"0|[1-9]\d*")  # a leading 0 is a whole number: "00" is two


class Bad(Exception):
    """A mangled name this demangler doesn't understand."""


class V0:
    """A v0 name read as a path, from `pos` on."""

    def __init__(self, text, pos):
        self.s, self.i = text, pos

    def peek(self):
        return self.s[self.i] if self.i < len(self.s) else ""

    def take(self):
        c = self.peek()
        if not c:
            raise Bad
        self.i += 1
        return c

    def opt(self, c):
        if self.peek() == c:
            self.i += 1
            return True
        return False

    def base62(self):
        """`_` is 0, `<digits>_` is the digits' value + 1."""
        if self.opt("_"):
            return 0
        n = 0
        while not self.opt("_"):
            n = n * 62 + BASE62.index(self.take())
        return n + 1

    def ident(self):
        """(disambiguator, name) of an identifier."""
        disambiguator = self.base62() if self.opt("s") else 0
        m = NUMBER.match(self.s, self.i)
        self.i = m.end()
        self.opt("_")
        name = self.s[self.i:self.i + int(m.group())]
        self.i += int(m.group())
        return disambiguator, name

    def back(self):
        """A reader at the offset a `B` points to, counted from after the `_R`."""
        target = self.base62() + 2
        if target >= self.i:  # only backwards, so a name can't loop
            raise Bad
        return V0(self.s, target)

    def path(self):
        c = self.take()
        if c == "C":
            return self.ident()[1]
        if c == "B":
            return self.back().path()
        if c == "N":
            ns = self.take()
            parent = self.path()
            disambiguator, name = self.ident()
            return f"{parent}::{{closure#{disambiguator}}}" if ns == "C" else f"{parent}::{name}"
        if c == "I":
            base = self.path()
            while not self.opt("E"):
                self.const() if self.opt("K") else self.ty()
            return base
        if c in "MXY":
            if c != "Y":
                if self.opt("s"):
                    self.base62()
                self.path()
            ty = self.ty()
            return f"<{ty}>" if c == "M" else f"<{ty} as {self.path()}>"
        raise Bad

    def const(self):
        """A const generic argument: its type, then its value up to `_`."""
        self.ty()
        self.opt("n")
        while not self.opt("_"):
            self.take()

    def ty(self):
        c = self.peek()
        if c in BASIC:
            self.i += 1
            return BASIC[c]
        if c == "B":
            self.i += 1
            return self.back().ty()
        if c in "RQPO":
            self.i += 1
            return {"R": "&", "Q": "&mut ", "P": "*const ", "O": "*mut "}[c] + self.ty()
        if c == "S":
            self.i += 1
            return f"[{self.ty()}]"
        if c == "A":
            self.i += 1
            inner = self.ty()
            self.const()
            return f"[{inner}; _]"
        if c == "T":
            self.i += 1
            while not self.opt("E"):
                self.ty()
            return "(..)"
        if c == "D":
            self.i += 1
            names = []
            while not self.opt("E"):
                names.append(self.path())
            if self.opt("L"):  # the trait object's lifetime
                self.base62()
            return "dyn " + " + ".join(names)
        return self.path()


def demangle(name):
    """The readable form of a Rust symbol, or `name` itself when it isn't one or isn't understood."""
    try:
        if name.startswith("_R"):
            return V0(name, 2).path()
    except (Bad, ValueError, IndexError, KeyError, AttributeError):
        pass
    return name
