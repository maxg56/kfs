NAME          := kfs.iso

PROFILE       ?= debug
ifeq ($(filter $(PROFILE),debug release),)
$(error PROFILE must be 'debug' or 'release', got '$(PROFILE)')
endif
BUILD_DIR     := build
CARGO_DIR     := $(BUILD_DIR)/cargo
ISO_DIR       := $(BUILD_DIR)/iso
KERNEL        := $(CARGO_DIR)/i686-kfs/$(PROFILE)/kernel
PROFILE_STAMP := $(BUILD_DIR)/profile
SYMBOLS       := $(abspath $(BUILD_DIR)/symbols.bin)

# The target comes from .cargo/config.toml.
CARGO_FLAGS   := --manifest-path kernel/Cargo.toml --target-dir $(CARGO_DIR)
ifeq ($(PROFILE),release)
CARGO_FLAGS   += --release
endif

# BIOS-only GRUB image keeps the ISO small (subject limit: 10 MB).
# Override for distros that ship grub2-* tools or modules elsewhere.
GRUB_MKRESCUE ?= grub-mkrescue
GRUB_DIR      ?= /usr/lib/grub/i386-pc
GRUB_SLIM     := --fonts= --locales= --themes= --compress=xz
OBJCOPY       ?= objcopy
NM            ?= nm
GRUB_LOG      := $(BUILD_DIR)/grub-mkrescue.log
ISO_MAX_BYTES := 10000000
QEMU          := qemu-system-i386 -cdrom $(NAME)

# Never leave a half-written ISO behind that looks up to date.
.DELETE_ON_ERROR:

all: $(NAME)

# The ISO gets a copy without debug info; gdb uses the full $(KERNEL).
$(NAME): $(KERNEL) boot/grub.cfg $(PROFILE_STAMP)
	@mkdir -p $(ISO_DIR)/boot/grub
	@$(OBJCOPY) --strip-debug $(KERNEL) $(ISO_DIR)/boot/kernel.bin
	@cp boot/grub.cfg $(ISO_DIR)/boot/grub/grub.cfg
	@# xorriso is chatty on stderr; keep its output in a log, show it only on failure.
	@$(GRUB_MKRESCUE) -d $(GRUB_DIR) $(GRUB_SLIM) -o $@ $(ISO_DIR) > $(GRUB_LOG) 2>&1 \
		|| { cat $(GRUB_LOG); exit 1; }
	@# Subject limit, see docs/adr/0003-subject-limits.md.
	@test $$(stat -c%s $@) -le $(ISO_MAX_BYTES) \
		|| { echo "$@ is over $(ISO_MAX_BYTES) bytes"; exit 1; }

# Always ask cargo; it only relinks (and so only bumps the mtime) when Rust, boot.asm,
# linker.ld or the Symbol table changed (see kernel/build.rs). Linked twice (ADR 0008): the
# first link, with the previous table (or none), gives the functions their addresses; the
# table built from it goes into the second. Functions precede the table, so they don't move.
$(KERNEL): FORCE
	@mkdir -p $(BUILD_DIR)
	@test -e $(SYMBOLS) || : > $(SYMBOLS)
	@KFS_SYMBOLS=$(SYMBOLS) cargo build --quiet $(CARGO_FLAGS)
	@NM=$(NM) python3 -B tools/symbols.py $(KERNEL) $(SYMBOLS)
	@KFS_SYMBOLS=$(SYMBOLS) cargo build --quiet $(CARGO_FLAGS)

# Rewritten only when PROFILE changes, so switching profiles rebuilds the ISO.
$(PROFILE_STAMP): FORCE
	@mkdir -p $(BUILD_DIR)
	@echo $(PROFILE) | cmp -s - $@ || echo $(PROFILE) > $@

run: $(NAME)
	$(QEMU)

# Starts halted with a gdb stub on :1234; attach with `gdb -ex 'target remote :1234' $(KERNEL)`.
debug: $(NAME)
	$(QEMU) -s -S

# Boots a test build in QEMU; results arrive over serial (see kernel/src/testing.rs).
test:
	@cargo test --quiet $(CARGO_FLAGS)

# Formatting and clippy, warnings are errors; CI runs this once (see .github/workflows/ci.yml).
lint:
	@cargo fmt --check --manifest-path kernel/Cargo.toml
	@cargo clippy --quiet $(CARGO_FLAGS) -- -D warnings
	@cargo clippy --quiet --tests $(CARGO_FLAGS) -- -D warnings
	@RUSTDOCFLAGS='-D warnings' cargo doc --quiet --no-deps --document-private-items $(CARGO_FLAGS)

# Types the manual-test steps into QEMU and saves a screenshot per step (see tools/checklist.py).
checklist: $(NAME)
	@python3 tools/checklist.py $(NAME) $(BUILD_DIR)/checklist

clean:
	@rm -rf $(BUILD_DIR)

fclean: clean
	@rm -f $(NAME)

# Sequential, so `make -j re` can't build while fclean deletes.
re:
	@$(MAKE) --no-print-directory fclean
	@$(MAKE) --no-print-directory all

FORCE:

.PHONY: all run debug test lint checklist clean fclean re FORCE
