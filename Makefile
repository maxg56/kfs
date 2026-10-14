NAME        := kfs.iso

TARGET      := i686-kfs
PROFILE     ?= debug
BUILD_DIR   := build
CARGO_DIR   := $(BUILD_DIR)/cargo
ISO_DIR     := $(BUILD_DIR)/iso
KERNEL      := $(CARGO_DIR)/$(TARGET)/$(PROFILE)/kernel

CARGO_FLAGS := --manifest-path kernel/Cargo.toml \
               --target $(CURDIR)/$(TARGET).json \
               --target-dir $(CARGO_DIR)
ifeq ($(PROFILE),release)
CARGO_FLAGS += --release
endif

# BIOS-only GRUB image keeps the ISO small (subject limit: 10 MB).
GRUB_DIR    := /usr/lib/grub/i386-pc
QEMU        := qemu-system-i386 -cdrom $(NAME)

all: $(NAME)

$(NAME): kernel boot/grub.cfg
	mkdir -p $(ISO_DIR)/boot/grub
	cp $(KERNEL) $(ISO_DIR)/boot/kernel.bin
	cp boot/grub.cfg $(ISO_DIR)/boot/grub/grub.cfg
	grub-mkrescue -d $(GRUB_DIR) -o $@ $(ISO_DIR)

# Cargo tracks Rust, boot.asm and linker.ld changes itself (see kernel/build.rs).
kernel:
	cargo build $(CARGO_FLAGS)

run: $(NAME)
	$(QEMU)

# Starts halted with a gdb stub on :1234; attach with `gdb -ex 'target remote :1234' $(KERNEL)`.
debug: $(NAME)
	$(QEMU) -s -S

clean:
	rm -rf $(BUILD_DIR)

fclean: clean
	rm -f $(NAME)

re: fclean all

.PHONY: all kernel run debug clean fclean re
