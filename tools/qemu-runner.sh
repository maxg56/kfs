#!/usr/bin/env bash
# Cargo runner: boots a Kernel ELF with QEMU's built-in Multiboot loader.
#
# - Test builds (named kernel-<hash>): no display, COM1 on the terminal, and the
#   isa-debug-exit status turned into a normal exit code (0 = all tests passed).
#   Override the time limit with KFS_TEST_TIMEOUT (seconds, default 60).
# - The plain `kernel` binary (`cargo run`): just boots it with a display.
set -u

kernel=$1

if [[ ${kernel##*/} == kernel ]]; then
    exec qemu-system-i386 -kernel "$kernel"
fi

limit=${KFS_TEST_TIMEOUT:-60}
# --foreground: otherwise timeout moves QEMU to a background process group, and on
# an interactive terminal `-serial stdio` gets it stopped (SIGTTOU/SIGTTIN) until the limit.
timeout --foreground "$limit" qemu-system-i386 \
    -kernel "$kernel" \
    -display none \
    -serial stdio \
    -device isa-debug-exit,iobase=0xf4,iosize=0x04 \
    -no-reboot
status=$?

case $status in
    33) exit 0 ;;                                  # ExitCode::Success (0x10 << 1 | 1)
    35) exit 1 ;;                                  # ExitCode::Failure
    124) echo "qemu-runner: timed out after ${limit}s (raise KFS_TEST_TIMEOUT?)" >&2; exit 1 ;;
    126 | 127) echo "qemu-runner: cannot run qemu-system-i386 (is it installed?)" >&2; exit 1 ;;
    *) echo "qemu-runner: QEMU exited with $status (crash or reset?)" >&2; exit 1 ;;
esac
