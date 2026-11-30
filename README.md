# SigmaOS-live-usb-builder

Live USB image creation and device flashing tool for SigmaOS.

## Features

- Image source management (ISO/IMG/RAW) with size verification
- Safe target device validation (rejects mounted/NVMe/system paths)
- Flash job state machine (Idle → Writing → Syncing → Done/Failed)
- Job persistence to `$XDG_STATE_HOME/sigmaos/live-usb-builder/`
- CLI: `verify`, `list`

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## See Also

- [SigmaOS Wiki](https://github.com/AaryanSinghChauhan09/sigmaos-wiki-staging)
