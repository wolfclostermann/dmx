# dmx-tui

A terminal UI for driving two AVSL/QTX `PAR-180` RGB+UV LED par cans
(item ref **154.039UK**) over a USB DMX512 interface, with a handful of
color-range-constrained lighting effects (sweep, pulse, chase, strobe,
twinkle, static).

## Hardware

- **Interface**: this machine has a bare FTDI FT232R USB-serial converter
  (`VID 0403` / `PID 6001`, enumerating on `COM3`) connected to the DMX line.
  That's the same silicon used by "Open DMX USB"-style adapters: there's no
  on-board smarts or packet protocol, so this program generates the DMX512
  signal itself — opening the port at 250,000 baud / 8N2 and bit-banging the
  break and mark-after-break timing before each 513-byte frame. See
  `src/dmx.rs` for the details. If your interface instead identifies itself
  as an **Enttec DMX USB PRO** (or similar smart interface with its own
  packet protocol), this code won't drive it correctly — let me know and the
  output engine would need swapping for that protocol instead.
- **Fixtures**: QTX PAR-180, 6x30W RGB+UV COB, supports 4-channel
  (`R G B UV`) or 8-channel (`R G B UV Master Program Speed Strobe`) DMX
  modes, selected and addressed via the fixture's own rear menu.

### Addressing the fixtures

On each fixture's control panel: `MENU` until the display shows `d***`,
then `UP`/`DOWN` to set the DMX start address, `ENTER` to confirm. Also set
`CH04`/`CH08` for 4- vs 8-channel mode via the `CH**` menu entry — this must
match what you select in the app's setup screen (`c`).

Defaults in this app: Par A at address **1**, Par B at address **9**, both
in **8-channel mode** (so you get the hardware master dimmer and strobe
channel in addition to RGB+UV). Addresses must not overlap — the app warns
if they do.

## Running

```
cargo run --release
```

On first run it auto-detects a USB-serial port (preferring the FTDI
adapter over legacy ports like `COM1`) and defaults to the addressing above.
Press `c` to open the setup popup and change the port, fixture addresses, or
channel mode; `Enter` applies and reconnects, `Esc` cancels.

### Keybindings

| Key | Action |
|---|---|
| `Tab` | Switch focus between the effect list and the parameters panel |
| `Up`/`Down` | Move selection within the focused panel |
| `Left`/`Right` (+`Shift` for a bigger step) | Adjust the selected parameter |
| `Enter` (effect list) | Enable/disable the highlighted effect for auto-cycling |
| `a` | Toggle auto-cycle through enabled effects, each running for its own duration |
| `Space` | Blackout toggle (forces all channels to 0 without losing settings) |
| `c` | Open setup (serial port / fixture addresses / channel mode) |
| `s` | Save current setup to config |
| `q` / `Esc` | Quit |

### Effects

All effects are constrained to a **hue range** (`Hue range start`/`end`,
in degrees around the color wheel) so you can, say, restrict everything to
blues-through-purples instead of a full rainbow.

- **Static color** — fixed color at `Color position` within the hue range.
- **Sweep** — hue ping-pongs across the range; `Fixture spread` offsets the
  two par cans' phase (0 = synced, 1 = opposite).
- **Pulse** — brightness breathes at `Speed`, hue fixed at `Color position`.
- **Chase** — fixtures alternate on/off (classic chase look).
- **Strobe** — uses the fixture's own hardware strobe channel (8ch mode
  only; falls back to no strobe byte in 4ch mode).
- **Twinkle** — each fixture drifts smoothly between random hues and
  brightness levels within the range. This is the default at startup: very
  slow (`Speed` 0.05), in a Halloween range of 270°→35° (purple, magenta,
  red, orange).

`Master dimmer` and `UV` are separate overall controls layered on top of
whichever effect is active.

Colour settings (hue range, position, saturation, brightness, master, UV)
are shared by every effect. Speed, spread and duration belong to each
effect separately: the bottom three parameter rows edit whichever effect is
selected. Defaults:

| Effect | Speed | Spread | Duration |
|---|---|---|---|
| Static | – | – | 30s |
| Sweep | 0.03 (~33s round trip) | 0.5 | 60s |
| Pulse | 0.2 (5s breath) | 1.0 (alternating) | 45s |
| Chase | 0.5 (1s per fixture) | 1.0 (alternating) | 20s |
| Strobe | 0.3 | – | 10s |
| Twinkle | 0.05 | – | 90s |

## Config

Settings (port, fixture addresses, channel mode) persist to the OS config
directory under `dmx-tui/config.toml` when you press `s`.
