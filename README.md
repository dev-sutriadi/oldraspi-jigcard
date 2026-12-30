# rjigcard

A lightweight X11 picture-card puzzle written in Rust for Raspberry Pi 1 (ARMv6) and Alpine Linux.

## Install

From the OldRaspi APK repository (see [apkrepo](https://github.com/dev-sutriadi/apkrepo) for setup):

```sh
sudo apk add rjigcard
```

Or unpack the archive from [Releases](https://github.com/dev-sutriadi/oldraspi-jigcard/releases):

```sh
sudo tar -C / -xzf rjigcard-v0.10.0-armv6.tar.gz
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
tap-tap also works. A finished picture is removed, the cards above fall down and the reserve above
each emptied column drops into it: 4 reserve cards per column in Normal rounds, 6 in Hard rounds
(on the 6x5 and 6x7 boards the two outer columns hold 7, so that every picture has its four cards).
A card that comes from a reserve
arrives face down and then turns over. Clear the board and the reserves to finish the round. The window can be resized or maximized; the
cards scale with it. Press **Q** to quit.

There are 206 pictures: landscapes, animals, sea life, flowers, rooms of a house, food, places
around town, toys and things, and drawings in coloured pencil, watercolour and oil pastel,
batik animals, miniature places, crochet, paper art and wooden toys. A picture used in a round rests for
the next 3 rounds. Cards are portrait (5:7).

## Changing the pictures

The pictures are stored as 144x200, 256-colour data in `assets/photos/` (no metadata).
`tools/photos.py SHEET assets/photos [FIRST]` (needs Pillow and numpy) cuts them from a sheet in
which dark lines separate the pictures, numbering from FIRST. If the number of pictures changes, update `TOTAL_SETS` in
`src/game.rs` and the list in `src/art.rs`.

The pictures were supplied by the author and are not covered by the MIT license of the code.
`assets/back.bin` is the card back of Ruztpi Solitaire, in the same format.
`tools/icon.py` draws the application icon. The text uses DejaVu Sans bitmaps (see
`src/font/LICENSE-DejaVu.txt`).

## Rounds and help

- Every fifth round (5, 10, 15, ...) is Hard.
- Normal / Hard board sizes (columns x rows):
  - Rounds 1-50: 4x4 / 6x5.
  - Rounds 51-100: 4x5 / 6x6.
  - Round 101 onward: 4x6 / 6x7.
- **HELP** removes one picture: 3 uses per Normal round, 1 per Hard round. It looks for 4 matching
  cards on the board, then 3 on the board plus 1 in reserve, then 2 plus 2.

## Releases

GitHub Actions builds every push for ARMv6. On `main`, when the version in `Cargo.toml` has no release
yet, it creates the tag `vX.Y.Z` and the GitHub Release. To publish a new version, raise the version
in `Cargo.toml`, then update `main/rjigcard/APKBUILD` in apkrepo.

## Status

Preview. Built and tested under QEMU; not yet tested on a physical Raspberry Pi 1.
