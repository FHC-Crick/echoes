PROFILE ?= debug

ifeq ($(PROFILE),release)
CARGO_PROFILE_FLAG := --release
else
CARGO_PROFILE_FLAG :=
endif

.PHONY: all kernel userspace run run-headless clean

all:
	$(MAKE) userspace
	$(MAKE) kernel

kernel:
	cargo build $(CARGO_PROFILE_FLAG)

userspace:
	cd userspace && cargo build --bins $(CARGO_PROFILE_FLAG)
	./userspace/pack.sh $(PROFILE)
	python3 userspace/pack-image.py

run: all
	cargo run $(CARGO_PROFILE_FLAG) -- uefi

run-headless: all
	cargo run $(CARGO_PROFILE_FLAG) -- uefi headless

clean:
	cargo clean
	rm -rf userspace/packed target/initrd.img
