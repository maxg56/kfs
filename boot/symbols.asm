; The Kernel's Symbol table (tools/symbols.py), included as raw bytes. The path comes from
; build.rs (-dSYMBOLS=...): an empty file means no symbols.

; Read-only data; linker.ld puts it last in .rodata, after .text, so adding it moves no function.
section .symbols progbits alloc noexec nowrite align=4
global symbol_table_start, symbol_table_end
symbol_table_start:
    incbin SYMBOLS
symbol_table_end:
