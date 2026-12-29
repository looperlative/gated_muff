# Copyright (C) 2026 Robert Amstadt
# SPDX-License-Identifier: GPL-3.0-only

# Native (host) build of the Gated Muff, for testing on the development
# machine. The build that ships to the MOD device is ./build-mod.sh - it
# cross-compiles with the LoopPad rootfs toolchain and packages a tarball.
#
#   make            native bundle in gated_muff.lv2/
#   make test       run the DSP unit tests (noise gate + upstream's)
#   make verify     load the native bundle with lilv and check it
#   make install    copy the bundle to ~/.lv2
#   make images     regenerate the modgui screenshot and thumbnail
#   make clean
#
# The DSP opens with #![feature(portable_simd)], so it needs nightly Rust. The
# toolchain is the one LoopPad_Unified/plugins/build-plugins.sh bootstraps for the
# dm-* plugins; nothing is installed into ~/.rustup or ~/.cargo.

LOOPPAD_ROOT ?= $(HOME)/Sources/LoopPad_Unified
RUST_HOME = $(LOOPPAD_ROOT)/plugins/build/rust
RUST_TOOLCHAIN = nightly-2026-08-08

export RUSTUP_HOME = $(RUST_HOME)/rustup
export CARGO_HOME = $(RUST_HOME)/cargo
export CARGO_TARGET_DIR = $(CURDIR)/build-test/target
CARGO = $(CARGO_HOME)/bin/cargo +$(RUST_TOOLCHAIN)

BUNDLE = gated_muff.lv2
PLUGIN = libgated_muff.so
ARTIFACT = $(CARGO_TARGET_DIR)/release/$(PLUGIN)
TTL = manifest.ttl gated_muff.ttl modgui.ttl

all: $(BUNDLE)

# cargo tracks its own dependencies, so always ask it.
$(ARTIFACT): FORCE
	$(CARGO) build --release --locked --offline --manifest-path lv2/Cargo.toml

$(BUNDLE): $(ARTIFACT) $(TTL) modgui
	rm -rf $(BUNDLE)
	mkdir -p $(BUNDLE)
	cp $(ARTIFACT) $(TTL) $(BUNDLE)
	cp -r modgui $(BUNDLE)/

test:
	$(CARGO) test --offline --manifest-path big_muff/Cargo.toml

images:
	python3 tools/make-modgui-images.py

# build-mod.sh runs the same check against the cross-built bundle.
verify: $(BUNDLE)
	python3 tools/verify-bundle.py $(BUNDLE)

install: $(BUNDLE)
	mkdir -p $(HOME)/.lv2
	cp -r $(BUNDLE) $(HOME)/.lv2/

clean:
	rm -rf $(BUNDLE) build-test

.PHONY: all test images verify install clean FORCE
