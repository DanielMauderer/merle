# merle

A RAW photo culler: browse a shoot folder fast, keep or reject, and persist the
decisions. 

## Crates

| Crate          | Kind | Purpose                                                       |
| -------------- | ---- | ------------------------------------------------------------- |
| `merle-photo`  | lib  | One file → preview, orientation, AF points, metadata          |
| `merle-photo-derive` | proc-macro | `#[derive(MetaFields)]` for `merle-photo` metadata |
| `merle-loader` | lib  | A folder → ordered listing, prev/next, preload cache          |
| `merle-cull`   | lib  | Culling logic: decisions, undo, persistence, tournament       |
| `merle-view`   | bin  | Fast-start viewer: zoom/pan, 100% on the AF point, dir mode   |
| `merle-app`    | bin  | The culler: full iced GUI for a culling session               |

Dependency direction:

```
merle-view -> merle-photo, merle-loader, merle-cull
merle-app  -> merle-photo, merle-loader, merle-cull
```

`merle-loader` builds on `merle-photo`; `merle-photo-derive` is internal to
`merle-photo`; `merle-cull` is a leaf crate (it owns ratings and their XMP
sidecars, keyed by photo path).

merle does not decode RAW data itself: `merle-photo` uses
[rawler](https://crates.io/crates/rawler) for RAW files and
[image](https://crates.io/crates/image) for raster formats (JPEG, PNG, TIFF, WebP, …;
not AVIF or HEIF). What merle adds on top
is reading AF points from the maker notes.

## Installing

```fish
winget install DanielMauderer.MerleView               # Windows
nix run github:DanielMauderer/merle                   # Nix (or add it as a flake input)
cargo install --locked --git https://github.com/DanielMauderer/merle merle-view  # anywhere with a Rust toolchain
```

A standalone `merle-view-x86_64-pc-windows-msvc.exe` is attached to every
[GitHub release](https://github.com/DanielMauderer/merle/releases). On Linux
the viewer needs a Vulkan driver and Wayland or X11 at runtime.

## Building

With Nix (devShell provides the toolchain, `cargo-nextest`, `bacon`,
`cargo-deny` and `typos`):

```fish
direnv allow    # or: nix develop
cargo build --workspace
```

Without Nix, `rust-toolchain.toml` pins 1.98.1 for rustup users:

```fish
cargo build --workspace
cargo test --workspace
```

## Checks

`just` wraps the common tasks — `just` on its own lists them:

```fish
just fmt        # format
just lint       # clippy, warnings as errors
just test       # nextest
just ci         # everything CI runs: fmt-check, lint, test, deny, typos
```

## Sample RAWs

`just samples` downloads a few Canon RAWs (EOS R7 CR3 RAW + C-RAW, EOS 7D CR2,
EOS 100D CR2, ~94 MB) from [raw.pixls.us](https://raw.pixls.us) into
`testdata/raw/` (git-ignored); `just samples --full` adds one sample per
supported RAW extension (~0.9 GB). The list lives in `testdata/raw-samples.txt`.
The files are CC0 1.0 (public domain) and are checked against pinned sha256
sums; reruns skip files that are already valid.

## Snapshot tests

`crates/merle-photo/tests/samples.rs` opens real files and snapshots the result
with [insta](https://insta.rs): metadata, preview size and a hash of the preview
pixels. The committed JPEGs in `testdata/fixtures/` always run (Linux only); the
RAW samples run with `just test-samples` (quick set) or `just test-samples-full`
(what CI runs). Review changed snapshots with `cargo insta review`.

## License

Copyright (C) 2026 Daniel Mauderer.

The library crates — `merle-photo`, `merle-loader`, `merle-cull` — are licensed
under the **Mozilla Public License 2.0** ([LICENSE-MPL](LICENSE-MPL)): you may
use them in a closed-source project, but changes to merle's own files must be
published under the MPL.

The binaries — `merle-app` and `merle-view` — are licensed under the **GNU
General Public License v3.0 or later** ([LICENSE-GPL](LICENSE-GPL)): a program
built from them, modified or not, stays free software.

Both licenses require that the copyright and license notices be kept in any
copy or derivative work.
