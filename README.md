# rjigcard

A lightweight X11 picture-card puzzle written in Rust for Raspberry Pi 1 (ARMv6) and Alpine Linux.

## Install

From the OldRaspi APK repository (see [apkrepo](https://github.com/dev-sutriadi/apkrepo) for setup):

```sh
sudo apk add rjigcard
```

Or unpack the archive from [Releases](https://github.com/dev-sutriadi/oldraspi-jigcard/releases):

```sh
sudo tar -C / -xzf rjigcard-v0.1.0-armv6.tar.gz
```

## Build and run

With the Rust toolchain and X11 development files installed:

```sh
cargo test --locked
cargo build --locked --release
./target/release/rjigcard
```

Runtime requires an X11 server with `DISPLAY` set. Progress is saved in `~/.rjigcard`.

## How to play

Each picture is cut into four cards (2x2). Drag a card, or a group already joined, to another place;
tap-tap also works. A finished picture is removed, the cards above fall down and the stock refills
the board. Clear the board and the stock to finish the round. Press **Q** to quit.

There are 60 pictures (12 scenes in 5 palettes). A picture used in a round rests for the next 3 rounds.
Cards are drawn in code as anti-aliased vectors (portrait 5:7, like playing cards), so there are no image files.

## Rounds and help

- Every fifth round (5, 10, 15, ...) is Hard.
- Normal / Hard board sizes (rows x columns):
  - Rounds 1-50: 4x4 / 6x5.
  - Rounds 51-100: 4x5 / 6x6.
  - Round 101 onward: 4x6 / 6x7.
- **HELP** removes one picture: 3 uses per Normal round, 1 per Hard round. It looks for 4 matching
  cards on the board, then 3 on the board plus 1 in stock, then 2 plus 2.

## Releases

GitHub Actions builds every push for ARMv6. On `main`, when the version in `Cargo.toml` has no release
yet, it creates the tag `vX.Y.Z` and the GitHub Release. To publish a new version, raise the version
in `Cargo.toml`, then update `main/rjigcard/APKBUILD` in apkrepo.

## Status

Preview. Built and tested under QEMU; not yet tested on a physical Raspberry Pi 1.
