# SigmaOS-live-usb-builder

Live USB image creation and device flashing tool for SigmaOS

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-live-usb-builder`
- **Depends on:** none declared
- **Test evidence:** `GitHub Actions CI workflow present (.github/workflows)`

## Modules

- `imaging`

## Overview

> Live USB image creation and device flashing tool for SigmaOS

Builds bootable SigmaOS live images and writes them to USB devices —
device discovery, image verification, and safe flashing.

## Details

- **Kind:** binary (`sigmaos_live_usb_builder`, module `imaging`)
- **Language:** Rust
- **Maturity:** implemented — see `COMPONENT.toml`
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-live-usb-builder <devices|list>            # discover targets
sigmaos-live-usb-builder flash <device> <image>    # write image
sigmaos-live-usb-builder verify <image>            # checksum/verify
sigmaos-live-usb-builder mounted                   # mounted volumes
sigmaos-live-usb-builder cli                       # CLI passthrough
```

`src/imaging.rs` handles image layout; flashing requires explicit device
selection — there is no default target.

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) —
  bootable images this tool writes
- [SigmaOS-install](https://github.com/AaryanSinghChauhan09/SigmaOS-install)

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-live-usb-builder)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
