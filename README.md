# rjigcard

Lightweight classic card-set puzzle for Raspberry Pi 1 (ARMv6), Alpine Linux and X11.

## Build
```sh
cargo build --release
```

Runtime dependency: X11 (libX11). Run from an X11 session:
```sh
rjigcard
```

## Rules implemented
- Normal and Hard rounds; every fifth round is Hard.
- Normal/Hard board dimensions: rounds 1–50: 4x4 / 6x5; 51–100: 4x5 / 6x6; 101+: 4x6 / 6x7.
- Help allowance: 3 per Normal round, 1 per Hard round.
- Help removes a four-card set, preferring 4 visible, then 3 visible + 1 stock, then 2 visible + 2 stock.
- Classic Windows 95/98-inspired X11 UI.

## Status
Initial playable foundation. Physical Raspberry Pi 1 testing is required before declaring the release production-ready. The card-set matching and stock/refill rules may be refined against the original game's exact rules.
