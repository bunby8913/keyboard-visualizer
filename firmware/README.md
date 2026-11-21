# Firmware: sporewoh minipeg48 / kowgary16 with the Padlet keymap

Reproducible, Docker-based builds of [Vial](https://get.vial.today/) firmware for
two sporewoh boards, plus a `padlet` keymap that stays permanently unlocked and
answers a raw-HID layer-state query used by Padlet's live key visualizer.

Nothing in this directory flashes automatically. `build.sh` only compiles;
`flash.sh` is the only script that talks to a keyboard, and only after you run it
against a board already in DFU mode.

| board     | padlet hex                     | vial-baseline hex                  | original (author) hex                    |
| --------- | ------------------------------ | ---------------------------------- | ---------------------------------------- |
| minipeg48 | `out/minipeg48-padlet.hex`     | `out/minipeg48-vial-baseline.hex`  | `original/sporewoh_minipeg48_vial.hex`   |
| kowgary16 | `out/kowgary16-padlet.hex`     | `out/kowgary16-vial-baseline.hex`  | `original/sporewoh_kowgary16_vial.hex`   |

## What the `padlet` keymap changes

`padlet` is `vial-baseline` plus exactly two changes. Everything else (layer
count, enabled features, `VIAL_KEYBOARD_UID`, VID/PID, product name, keymap
contents, encoder map) is identical.

1. **Permanently unlocked.** The fork's Vial build reads the make variable
   `VIAL_INSECURE` (`builddefs/build_vial.mk` adds `-DVIAL_INSECURE`), which sets
   `vial_unlocked = 1` at boot in `quantum/vial.c`. As a result there is no
   unlock combo, and `VIAL_UNLOCK_COMBO_ROWS` / `VIAL_UNLOCK_COMBO_COLS` are
   dropped from `config.h` (they are only compiled when insecure mode is *off*).
   This is what lets Padlet read and rewrite the keymap without the usual
   hold-two-keys ritual.
2. **Layer-state query.** `keymap.c` implements `raw_hid_receive_kb()` (the weak
   hook `quantum/via.c` calls for unknown command IDs) and answers a small
   custom raw-HID command with the current `layer_state` and
   `default_layer_state`.

The baseline keymaps exist to prove the toolchain reproduces the author's
builds. The only source change is the minipeg48 UID typo fix (the fork has
`0xEEqqq`, which does not compile; the board reports uid `24a02dc8933511ee`).

UIDs are load-bearing: Padlet's `.vil` backups are restored by keyboard UID, so
they must never change.

```
minipeg48  VIAL_KEYBOARD_UID {0x24, 0xA0, 0x2D, 0xC8, 0x93, 0x35, 0x11, 0xEE}
kowgary16  VIAL_KEYBOARD_UID {0x8C, 0x1D, 0x61, 0x7D, 0x16, 0xAD, 0x4E, 0x18}
```

## Security note

A `padlet` build is **permanently unlocked**. Vial's unlock check protects
against accidental or malicious keymap changes; insecure mode removes it
completely:

- any local program that can open the keyboard's raw HID interface can read and
  rewrite every layer, macro and setting in EEPROM;
- the firmware also accepts the bootloader-jump command without an unlock step,
  so such a program can reboot the board into DFU mode;
- in DFU mode anyone can replace the firmware itself.

Only install a `padlet` build if you are comfortable with that. Use
`vial-baseline` if you want the stock locked behaviour (but then Padlet cannot
change the keymap without holding the unlock combo).

## Layer query protocol

Request and response are single 32-byte raw HID reports. The first byte (`0x70`)
is an otherwise unused VIA command ID, so `via.c` passes it to
`raw_hid_receive_kb()`. `via.c` sends the same buffer back afterwards; the
keymap must not call `raw_hid_send()` itself.

Request:

| byte | value | meaning          |
| ---- | ----- | ---------------- |
| 0    | `0x70`| command id       |
| 1    | `0x50`| magic            |
| 2    | `0x01`| query subcommand |

Response for a valid request:

| bytes | value                                   |
| ----- | --------------------------------------- |
| 3     | `0x01` protocol version                 |
| 4..7  | `layer_state` as `uint32_t`, little endian |
| 8..11 | `default_layer_state` as `uint32_t`, little endian |

Unknown command IDs handled by this hook set `data[0] = 0xFF`
(`id_unhandled`), which is what VIA/Vial expect. The check requires
`length >= 12`.

The firmware's native `layer_state` width follows `DYNAMIC_KEYMAP_LAYER_COUNT`
(8-bit for minipeg48 with 6 layers, 16-bit for kowgary16 with 10 layers); the
response always zero-extends it to the four wire bytes.

## Building

Requirements: Docker (with permission to run containers), `git`, `rsync`,
`python3`. No host AVR toolchain needed.

```sh
firmware/build.sh minipeg48 padlet          # default keymap is padlet
firmware/build.sh minipeg48 vial-baseline
firmware/build.sh kowgary16 padlet
firmware/build.sh kowgary16 vial-baseline
```

`build.sh`:

1. shallow-clones `https://github.com/ChrisChrisLoLo/vial-qmk` at the pinned
   commit into `firmware/.work/vial-qmk` if missing, and refuses to continue if
   HEAD is not the pinned commit;
2. applies `patches/0001-python312-ast-constant.patch` (see below);
3. rsyncs `firmware/keyboards/sporewoh/<board>/keymaps/<keymap>/` over the
   tree's keymap directory;
4. runs, inside `qmkfm/qmk_cli` as your uid/gid, `pip install` of the tree's
   python `requirements.txt` into `/tmp`, initialises only the AVR submodules
   (`lib/lufa`, `lib/printf`), and builds with `make SKIP_GIT=yes
   sporewoh/<board>:<keymap>`;
5. copies the hex to `firmware/out/<board>-<keymap>.hex` and fails if it is
   larger than **28672 bytes** (atmega32u4 with the 0x7000 atmel-dfu
   bootloader).

`SKIP_GIT=yes` prevents the make system from running `qmk git-submodule
--sync`, which would download ChibiOS, pico-sdk and LVGL for an AVR build. The
only cost is a placeholder build date in `version.h`; `BUILD_ID` is random on
every build anyway.

### Pinned inputs

| item          | value |
| ------------- | ----- |
| source        | `https://github.com/ChrisChrisLoLo/vial-qmk` branch `sporewoh` |
| commit        | `9a07d56eb8a259b32747f429a2de8a89826ccdc2` |
| image         | `qmkfm/qmk_cli:1.2.0` (`latest`) |
| image digest  | `sha256:b7d7fa8fb4432b569931de5ad59098cb788f440ed61a62c5126746b71aee0f4a` |
| MCU           | atmega32u4, `BOOTLOADER = atmel-dfu` |
| max app size  | 28672 bytes |

The image's AVR toolchain is `avr-gcc 15.2.0` (crosstool-NG). That is newer
than whatever built the author's hexes, which is why sizes differ slightly.

### Compatibility patch

The fork predates Python 3.12. Its `lib/python/qmk/math.py` uses `ast.Num` and
`node.n`, both removed in 3.12, while the current `qmkfm/qmk_cli` image ships
Python 3.14. Without the patch every build dies with:

```
AttributeError: module 'ast' has no attribute 'Num'
```

`patches/0001-python312-ast-constant.patch` switches that one function to
`ast.Constant` / `node.value`. It only affects numbers parsed out of
`info.json`. `build.sh` applies it idempotently and aborts if the tree has other
local modifications.

## Flashing

Prerequisites:

- `dfu-programmer` and `lsusb` on the host;
- the udev rule in `50-atmel-dfu.rules`, installed as
  `/etc/udev/rules.d/50-atmel-dfu.rules`:

```
SUBSYSTEMS=="usb", ATTRS{idVendor}=="03eb", ATTRS{idProduct}=="2ff4", TAG+="uaccess"
```

Install/refresh it with:

```sh
sudo install -m 0644 firmware/50-atmel-dfu.rules /etc/udev/rules.d/50-atmel-dfu.rules
sudo udevadm control --reload-rules
```

That grants the logged-in user access to the Atmel DFU device, so
`dfu-programmer` works without `sudo`.

### Procedure (backup first)

1. **Back up in Padlet** before flashing: Configure / keyboard menu -> Save
   backup, and keep the `.vil` file.
2. Build the hex (above).
3. Put the board in DFU mode: Padlet's "Reboot to bootloader", the bootloader
   key, or the reset button. The board disappears from Padlet and shows up as
   `03eb:2ff4`.
4. Flash:

   ```sh
   firmware/flash.sh minipeg48 padlet
   ```

   The script validates the hex exists and fits, then waits up to 60 seconds
   for `03eb:2ff4` to appear. If nothing appears it exits without touching
   anything. Once found it runs:

   ```sh
   dfu-programmer atmega32u4 erase --force
   dfu-programmer atmega32u4 flash firmware/out/minipeg48-padlet.hex
   dfu-programmer atmega32u4 launch
   ```

5. The keyboard reconnects as a normal device. Open Padlet and import the
   backup: Configure (vertical dots) -> Import -> select the `.vil` file.

**Flashing resets the EEPROM keymap to the firmware default.** Vial stores a
`BUILD_ID` magic in EEPROM and `BUILD_ID` is regenerated randomly for every
build, so the first boot after any new flash sees invalid EEPROM data and
restores the keymap compiled into the hex. That is why the backup/import step is
not optional.

### Rolling back

```sh
firmware/flash.sh --restore-original minipeg48
firmware/flash.sh --restore-original kowgary16
```

This flashes the author's published stock Vial hex from `firmware/original/`
(same DFU wait and same erase/flash/launch sequence). Those files are the
author's GPL firmware, downloaded from
<https://github.com/ChrisChrisLoLo/bancouver40/tree/main/firmware>
(`sporewoh_minipeg48_vial.hex`, `sporewoh_kowgary16_vial.hex`); they are kept
byte-for-byte so a rollback gets you back to a known state.

## Built sizes

Limit: 28672 bytes (0x7000). Published sizes are from the same author directory
as the original hexes.

| board     | keymap        | size  | free  | published | delta |
| --------- | ------------- | ----- | ----- | --------- | ----- |
| minipeg48 | vial-baseline | 26350 | 2322  | 26924     | -574  |
| minipeg48 | padlet        | 26094 | 2578  | 26924     | -830  |
| kowgary16 | vial-baseline | 26892 | 1780  | 27518     | -626  |
| kowgary16 | padlet        | 26614 | 2058  | 27518     | -904  |

The padlet builds are *smaller* than the baselines: insecure mode compiles out
the unlock-combo handling and the lock path, which more than offsets the added
layer-query hook. The gap to the published hexes is the newer avr-gcc.

## Layout

```
firmware/
├── build.sh                     # clone + build in Docker, size check
├── flash.sh                     # DFU flash / rollback (only script that talks to hardware)
├── 50-atmel-dfu.rules           # udev rule, install to /etc/udev/rules.d/
├── README.md
├── patches/
│   └── 0001-python312-ast-constant.patch
├── keyboards/sporewoh/<board>/keymaps/
│   ├── vial-baseline/           # fork's vial keymap, minipeg48 UID typo fixed
│   └── padlet/                  # vial-baseline + insecure mode + layer query
├── original/                    # author's published hexes (rollback)
├── out/                         # build output (gitignored)
└── .work/                       # disposable clone + build tree (gitignored)
```

To start completely fresh: `rm -rf firmware/.work firmware/out` and rebuild.

## Licensing

QMK and Vial are GPL-2.0-or-later; the keyboard definitions and keymaps here are
derived from the author's GPL firmware. The two hexes in `original/` are the
author's published GPL builds and are redistributed unmodified for rollback.
