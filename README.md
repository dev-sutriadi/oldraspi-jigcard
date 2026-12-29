# rjigcard

A lightweight X11 card-set puzzle written in Rust for Raspberry Pi 1 (ARMv6) and Alpine Linux.

## Build and run

The executable and Cargo binary name is **`rjigcard`**.

On Alpine Linux, install the Rust toolchain and X11 development files, then build:

```sh
cargo build --release
./target/release/rjigcard
```

Runtime requires an X11 server and `DISPLAY` to be set. Quit with **Q**.

## Round configuration

- There are two modes: Normal and Hard.
- Every fifth round (5, 10, 15, ...) is Hard.
- Normal / Hard board sizes:
  - Rounds 1–50: 4×4 / 6×5.
  - Rounds 51–100: 4×5 / 6×6.
  - Round 101 onward: 4×6 / 6×7.
- Help allowance: 3 uses per Normal round and 1 use per Hard round.

## Four-card help

A set always consists of exactly four cards with the same value. Help checks the board and stock in this order:

1. Four matching cards on the board.
2. Three matching board cards and one matching stock card.
3. Two matching board cards and two matching stock cards.

Only a complete set is removed. A successful help use removes the visible cards and the required matching stock cards, and consumes one help. If no complete set is available, the help allowance is unchanged.

## Controls

- Click a card to select it.
- Click another card of the same value to clear a four-card group when at least four matching cards are visible.
- Click **HELP** to apply the four-card help rule.
- Press **Q** to quit.

## Build and release workflow

Use **Actions → Build, tag and release rjigcard → Run workflow** and enter a version such as `0.1.0`. The workflow builds in an ARMv6 Alpine environment first; only after a successful build does it create and push `vVERSION`, then publish a GitHub Release containing the ARMv6 archive and SHA-256 checksum.

## Validation status

The repository contains an early playable implementation, not a finished recreation of the reference game. The X11 interface and interaction model are still minimal, and the release workflow has not yet been executed successfully. Do not treat the binary as a verified release until GitHub Actions passes and the resulting build is tested on a physical Raspberry Pi 1 Model B.
