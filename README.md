# Gated Muff — LV2 plugin

![Gated Muff pedal](modgui/screenshot-gated-muff.png)

Dave Mollen's [dm-BigMuff](https://github.com/davemollen/dm-BigMuff) (a model of
the Electro-Harmonix Op-Amp Big Muff Pi) with an adjustable noise gate. Mono in,
mono out. Installs **alongside** dm-BigMuff on the LoopPad, not over it: the URI,
bundle and `.so` names are all different, so existing pedalboards are untouched.

| | |
|---|---|
| `make` | native x86 bundle in `gated_muff.lv2/`, for testing on the desktop |
| `./build-mod.sh` | aarch64 bundle, packaged as `gated_muff-lv2-aarch64.tar.gz` for the LoopPad MOD device |

## Why this exists

A Big Muff at high Sustain turns the guitar's noise floor into loud hiss between
notes. Measured through the native build with ‑73 dB of input noise and Sustain
at maximum: **‑48.6 dBFS** of hiss once the note has stopped. With the gate at
‑50 dB the same tail is digital silence, and the note itself is unchanged.

## Where the code comes from

Forked from dm-BigMuff at commit `9b3cef48` (23 Mar 2026), the same pin
`LoopPad_Unified/plugins/plugins.list` builds. The circuit model in `big_muff/` is
upstream's, unchanged apart from added copyright notices; the additions are:

- `big_muff/src/noise_gate.rs` — the gate, with its unit tests
- the gate parameters in `big_muff/src/params.rs` and the call at the end of
  `BigMuff::process` in `big_muff/src/lib.rs`
- two extra control ports in `lv2/src/lib.rs`, and the new URI

To diff against upstream:

```sh
git diff --no-index ~/Sources/LoopPad_Unified/plugins/build/src/dm-BigMuff/big_muff big_muff
```

## How the gate works

**It detects on the clean input and applies its gain to the fuzz output.** The
fuzz compresses everything to near-constant level, so after it a decaying note
and the hiss between notes look the same; before it the note is still falling
away and the noise floor is still well below it. Applying the gain after the
fuzz removes the amplified input noise and the noise the gain stages add.

- Peak envelope follower on |input|: instant attack, 10 ms decay.
- Opens above the threshold; closes only below threshold − 6 dB (hysteresis,
  so a tail sitting at the threshold does not chatter), after a 20 ms hold.
- Opens in about 1 ms. Closes exponentially, falling 60 dB in the Release time.
- The gain snaps to exactly 1 and exactly 0 at the ends, so the open gate is
  bit-transparent and the closed one is true silence with no denormals.
- **Gate fully down (‑80 dB) disables it** and the pedal is stock dm-BigMuff.

## Controls

| Port | Range | Default | |
|---|---|---|---|
| Vol | 0 – 1 | 0.5 | Output level (cubed, as upstream). |
| Tone | 0 – 1 | 0.5 | Upstream's tone stack. |
| Sustain | 0 – 1 | 0.5 | Fuzz gain. |
| Gate | ‑80 – ‑20 dB | ‑60 dB | Threshold on the clean input. ‑80 is Off. Raise it until the hiss stops between notes; too high and note tails are cut short. |
| Release | 5 – 500 ms | 80 ms | Logarithmic. Time to fade 60 dB once the gate closes. Short is a hard, choppy gate; long lets tails ring out. |

## Building

Both builds need nightly Rust (the DSP uses `portable_simd`). They borrow the
toolchain that `~/Sources/LoopPad_Unified/plugins/build-plugins.sh` bootstraps
into `plugins/build/rust`, and its cargo registry already holds every
dependency, so cargo runs `--offline --locked`. If that directory is missing,
run `plugins/build-plugins.sh dm-BigMuff` once. Set `LOOPPAD_ROOT` if the tree is
not at `~/Sources/LoopPad_Unified`.

```sh
make test      # noise-gate unit tests, plus upstream's
make verify    # build the native bundle and load it with lilv
make images    # regenerate the modgui screenshot and thumbnail (needs Pillow)
```

`build-mod.sh` links through the LoopPad rootfs gcc
(`Buildroot/build/output/host/bin/aarch64-buildroot-linux-gnu-gcc`), so the
`.so` is ABI-identical to the image. It then refuses to package unless the
`.so` is aarch64, the modgui is present, and lilv loads the bundle with the
expected URI, ports, ranges and modgui files (`tools/verify-bundle.py`). The
finished `.so` needs only `libc`, `libm` and `libgcc_s`.

## Installing on the LoopPad

```sh
./build-mod.sh --deploy root@HOST
ssh root@HOST '/etc/init.d/S65modhost restart && /etc/init.d/S66modui restart'
```

or by hand:

```sh
scp gated_muff-lv2-aarch64.tar.gz root@HOST:/tmp/
ssh root@HOST 'mkdir -p /data/mod/lv2 && gzip -dc /tmp/gated_muff-lv2-aarch64.tar.gz | tar xf - -C /data/mod/lv2'
ssh root@HOST '/etc/init.d/S65modhost restart && /etc/init.d/S66modui restart'
```

The bundle goes in `/data/mod/lv2`, the only writable directory in `LV2_PATH`,
so it survives an A/B upgrade. The device's BusyBox tar has no `-z`, hence the
separate `gzip -dc`. **Restart `mod-host` before `mod-ui`**: `S66modui` refuses
to start while mod-host is down, and each builds its lilv world only at start.

## The MOD pedal UI

dm-BigMuff's orange "boxy" pedal, knob filmstrip and footswitch (GPL-3.0, like
this plugin), with the stylesheet reworked for five knobs: Vol / Tone / Sustain
on the first row, Gate / Release centred under them, and the brand box moved
down and shrunk to clear them. The screenshot and thumbnail are composited from
the same assets by `tools/make-modgui-images.py`.

## The plugin URI

```
http://looperlative.com/plugins/gated_muff
```

**Do not change it once a pedalboard references it**; the board would load with
the pedal silently missing. It appears in `manifest.ttl` (twice),
`gated_muff.ttl`, `modgui.ttl`, `#[uri(...)]` in `lv2/src/lib.rs`, and
`tools/verify-bundle.py`, which fails the build if they disagree.

## Building without the LoopPad system tree

`make` and `build-mod.sh` borrow the Rust toolchain from the LoopPad system's
own build tree, which is not public. You can use a public one instead. These
steps were tested on Ubuntu 24.04.

### Getting cargo

Install `rustup`, then the nightly Rust this pedal is tested with. The ARM target
is only needed for the ARM build below.

```sh
sudo apt install make gcc lv2-dev git rustup
rustup toolchain install nightly-2026-08-08 --profile minimal \
    --no-self-update --target aarch64-unknown-linux-gnu
```

If your system has no `rustup` package, get it from <https://rustup.rs>.

The Makefile builds offline, so download the libraries once first:

```sh
cargo +nightly-2026-08-08 fetch --locked --manifest-path lv2/Cargo.toml
cargo +nightly-2026-08-08 fetch --locked --manifest-path big_muff/Cargo.toml
```

### For an ordinary PC

```sh
make CARGO="cargo +nightly-2026-08-08" \
    RUSTUP_HOME="$HOME/.rustup" CARGO_HOME="$HOME/.cargo"
```

The finished bundle is `gated_muff.lv2/`. `make test` and `make verify` take the
same settings (`make verify` also needs `python3-lilv`).

### For 64-bit ARM Linux

Ubuntu's own ARM cross-compiler does the linking:

```sh
sudo apt install gcc-aarch64-linux-gnu
export CARGO_BUILD_TARGET=aarch64-unknown-linux-gnu
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
make CARGO="cargo +nightly-2026-08-08" \
    RUSTUP_HOME="$HOME/.rustup" CARGO_HOME="$HOME/.cargo" \
    ARTIFACT=build-test/target/aarch64-unknown-linux-gnu/release/libgated_muff.so
unset CARGO_BUILD_TARGET CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER
```

This replaces any PC build in `gated_muff.lv2/`. Copy that directory to
`~/.lv2/` on the ARM computer. Built on Ubuntu 24.04, the plugin needs glibc
2.33 or newer there. It has not been tried on a LoopPad; `build-mod.sh` is still
the way to build for that.

## Credits

This pedal is a modified version of **[dm-BigMuff](https://github.com/davemollen/dm-BigMuff)
by Dave Mollen**. The original plugin, its sound and its pedal artwork are their
work. Please see the original project, and support it if you like the pedal.
The changes made here are Robert Amstadt's, and any faults in them are not Dave
Mollen's.

Some of the pictures, such as the footswitch, also appear in
[MOD Audio's mod-ui](https://github.com/mod-audio/mod-ui).

## License

Copyright (C) 2024-2026 Dave Mollen (dm-BigMuff)\
Modifications Copyright (C) 2026 Robert Amstadt

GPL-3.0, the license of dm-BigMuff. This program is free software: you can redistribute
it and/or modify it under the terms of version 3 of the GNU General Public
License, as published by the Free Software Foundation. It comes with NO
WARRANTY. See [LICENSE](LICENSE). Each source file says whether it is unchanged
from dm-BigMuff, modified, or new; the copyright notices at the top of the files were
added here.

The plugin is built with
[rust-lv2](https://github.com/davemollen/rust-lv2) (MIT or Apache-2.0), which
cargo downloads. [`CREDITS.txt`](CREDITS.txt) lists the libraries inside the
compiled plugin, and `licenses/` has their license texts.

Electro-Harmonix Op-Amp Big Muff Pi is a trademark or trade name of another
manufacturer and was used merely to identify the product whose sound was
reviewed in the creation of this product.
