# Padlet

Padlet is a desktop companion app for Vial-based macro keyboards (developed and tested against two: the sporewoh **kowgary16** 4×4 and the sporewoh **minipeg48** 4×12 ortholinear — any Vial keyboard should be detected). It mirrors what the keyboard is doing right now, lets you reconfigure every key, macro, tap-dance and encoder slot, and keeps an always-on-top HUD on your desktop. Built with Tauri 2 + Vue 3 + TypeScript on the frontend and a Rust core that owns all device communication over Vial/VIA HID.

## Features

- **Live view** — a read-only mirror of the pad: active layer (with source simulated/firmware), per-key labels derived from the device keymap plus your own display labels, pressed-key highlighting, and a preview of any layer without touching the pad.
- **HUD** — a compact, always-on-top, draggable and resizable window showing the active layer's 4×4 grid with live press highlights.
- **Configure** — per-key editor: plain keys, shortcuts (per-OS friendly naming — ⌘ on macOS, Super on Linux), media, mouse, layer actions (MO/TG/TO/OSL/TT/DF/LT), text macros with automatic slot picking and a buffer budget, macro step editor with chord recording, and tap-dances. Edits land in a local draft; nothing is written until you review the diff.
- **Review & apply** — before/after diff of every change, optional `.vil` backup of the current device config, write progress, verification result, and label/icon-only changes saved app-side without touching the device.
- **Backups** — export/import `.vil` files compatible with the Vial app; the current device config is backed up automatically on first connect of each keyboard, before the first write.
- **Per-device profiles** — layer names/colors, key labels and macro names are stored per keyboard, so a second keyboard gets its own profile. When you switch keyboards, any pending (unsaved) draft changes are discarded and Padlet tells you via a toast, so edits never land on the wrong device.
- **Vial unlock flow** — the pad ships locked; Padlet guides the unlock sequence and unlocks macros and live key monitoring.
- **Linux first-run help** — a copy-pasteable udev rule sheet when the pad is visible but not openable.

## Requirements

- Node.js 20+
- Rust stable
- Linux: `webkit2gtk-4.1` and `libayatana-appindicator` (plus the usual Tauri prerequisites: `build-essential`, `libssl-dev`, `librsvg2-dev`, `libgtk-3-dev`)
- macOS: Apple Silicon, Xcode command-line tools

## Development

```sh
npm install
npm run tauri dev
```

Plain frontend development against a mock device (no pad needed):

```sh
npm run dev
```

Tests and typecheck:

```sh
npm test          # vitest (frontend)
cargo test        # run inside src-tauri/
```

## Build

```sh
npm run tauri build -- --no-bundle
# binary: src-tauri/target/release/padlet
```

AppImage (Linux):

```sh
npm run tauri build -- --bundles appimage
```

## Linux setup (udev rule)

On Linux, raw HID devices (`/dev/hidraw*`) belong to `root:root` with mode `0600`. Create a udev rule that grants your desktop session access via `uaccess` — no group changes, no chmod:

```sh
echo 'KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{serial}=="*vial:f64c2b3c*", MODE="0660", TAG+="uaccess"' | sudo tee /etc/udev/rules.d/59-vial.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Then unplug and replug the pad. Padlet shows this exact sheet (with copy buttons) when it detects the device but cannot open it. You install the rule yourself — Padlet never runs sudo.

## Hyprland setup

The HUD window has title **Padlet HUD** (class `padlet`). To float and pin it, add a window rule and reload.

On Hyprland 0.57+ the config is Lua (`~/.config/hypr/hyprland.lua`); add:

```lua
hl.window_rule({ match = { title = "^(Padlet HUD)$" }, float = true, pin = true })
```

Verified working on Hyprland 0.57.2 — the HUD maps floating and pinned (it already sizes itself to 260×300).

On Hyprland 0.53–0.56 with `hyprland.conf`, use the hyprlang form instead:

```ini
windowrule = match:title ^(Padlet HUD)$, float on, pin on
```

Reload with `hyprctl reload`.

For the tray icon, make sure Waybar's tray module is enabled — it must be listed in `modules-right` (e.g. `"tray"`). It already is on the dev machine.

## Display settings

Keycap text on high-DPI displays (e.g. 2256×1504 at scale 1) can look small, so Padlet lets you set the sizes yourself — gear icon in the top bar → **Display**:

- **Key text size** (80–200 %, step 10) — scales all keycap text in the Live view and Configure (labels, sub-labels, badges, coords, icons). Default 100 %.
- **HUD text size** (80–200 %, step 10) — the same scaling inside the HUD overlay. Default 100 %.
- **HUD key size** (40–96 px, step 2) — the size of one key cell in the HUD; the HUD window resizes itself to fit. Default 54 px.

Changes preview live while you drag the sliders and are saved automatically; both windows pick them up instantly. **Reset to defaults** restores 100 % / 100 % / 54 px. Keyboard shortcuts in the main window: **Ctrl/Cmd + `=` / `-`** raise/lower the key text size by 10 %, **Ctrl/Cmd + `0`** resets it (ignored while typing in a field or recording a shortcut). A tiny preview keycap in the popover shows the chosen key text size.

## Usage

- **Unlock** — the pad ships Vial-locked. In Padlet, hit the "Locked" chip, press **Start**, and hold the two highlighted keys (**0,0 and 0,1**) for about 10 seconds. While unlocking the keyboard **ignores all keys** (nothing types, including the held keys), releasing early restarts the count, and there is no software cancel — **replug the keyboard to abort** (Padlet's Stop button tells you the same). Once unlocked it stays unlocked until the keyboard is unplugged, and Padlet never re-locks it. Unlocking is required for live key presses and for writing macros.
- **Live view** — watch layer changes and key presses as they happen. The active layer is simulated by Padlet; if it drifts (see limitations), use "Reset to Base".
- **HUD** — the compact overlay shows the active layer's keys with press highlights; drag it by its header, resize it from the bottom-right grip.
- **Configure** — pick a layer, click a key, choose what it does. Text/macros/tap-dances and labels live in a local draft; "Review & apply" shows the diff and writes to the pad (with an optional `.vil` backup first). Layer names/colors and macro names save to Padlet's profile immediately (app-side only).
- **Backups** — `~/.config/dev.bobby.padlet/backups` on Linux, `~/Library/Application Support/dev.bobby.padlet/backups` on macOS. `.vil` files import/export cleanly with the Vial app.

## Known limitations

- The active layer is **simulated** from key events and can drift in edge cases: tap-hold timing, layers switched by combos or tap-dances, or Padlet starting while a non-default layer is active. Use **Reset to Base** in the Live view.
- Key-press mirroring and layer tracking require the pad to be unlocked.
- The rotary encoder UI is hidden (no knob installed).
- `.vil` export/import covers keymap, macros, tap-dances and combos; key overrides and QMK settings are not exported.

## Roadmap

- Companion firmware (VIAL_INSECURE + a layer-state query) for true firmware-reported layer state — for the first companion-firmware flash you don't need Vial unlock: **hold Esc (key 0,0) while plugging the keyboard in** to enter the bootloader directly (note: this enters DFU immediately; take a `.vil` export first, since flashing resets the keymap)
- HUD auto-hide and a global shortcut toggle
