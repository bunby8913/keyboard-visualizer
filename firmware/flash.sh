#!/usr/bin/env bash
# Flash a prebuilt hex for the sporewoh minipeg48 / kowgary16 over Atmel DFU.
#
# Usage:
#   firmware/flash.sh <board> [keymap]          # firmware/out/<board>-<keymap>.hex
#   firmware/flash.sh --restore-original <board> # firmware/original/sporewoh_<board>_vial.hex
#
#   board:  minipeg48 | kowgary16
#   keymap: padlet (default) | vial-baseline
#
# The board must already be in DFU mode (BOOTLOADER key / Padlet "Reboot to
# bootloader" / reset button); this script polls lsusb for up to 60 seconds.
# It does not modify the keymap EEPROM, but a fresh firmware usually starts
# from the keymap compiled into it.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
MAX_APP_SIZE=28672
DFU_VID_PID="03eb:2ff4"
DFU_TIMEOUT=60

usage() {
    cat <<EOF
Usage: $(basename "$0") <board> [keymap]
       $(basename "$0") --restore-original <board>

  board   minipeg48 | kowgary16
  keymap  padlet (default) | vial-baseline

Flashes an already built hex over Atmel DFU (03eb:2ff4).
EOF
}

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

hex_size() {
    python3 - "$1" <<'PY'
import sys

lo = 1 << 32
hi = 0
for line in open(sys.argv[1], encoding="ascii"):
    line = line.strip()
    if not line.startswith(":"):
        continue
    raw = bytes.fromhex(line[1:])
    count = raw[0]
    addr = (raw[1] << 8) | raw[2]
    rectype = raw[3]
    if rectype == 0x00:  # data
        lo = min(lo, addr)
        hi = max(hi, addr + count)
if hi == 0:
    sys.exit("no data records in hex file")
if lo != 0:
    sys.exit(f"unexpected hex start address 0x{lo:04x}")
print(hi)
PY
}

[[ $# -ge 1 ]] || {
    usage >&2
    exit 2
}

RESTORE_ORIGINAL=no
if [[ "$1" == "--restore-original" ]]; then
    RESTORE_ORIGINAL=yes
    shift
fi

BOARD="${1:-}"
KEYMAP="${2:-padlet}"

if [[ -z "$BOARD" ]]; then
    usage >&2
    exit 2
fi

case "$BOARD" in
    minipeg48 | kowgary16) ;;
    *)
        printf 'error: unknown board %q\n\n' "$BOARD" >&2
        usage >&2
        exit 2
        ;;
esac

if [[ "$RESTORE_ORIGINAL" == yes ]]; then
    if [[ $# -gt 1 ]]; then
        die "--restore-original takes only a board name"
    fi
    HEX="$SCRIPT_DIR/original/sporewoh_${BOARD}_vial.hex"
    WHAT="the author's published $BOARD vial firmware"
else
    case "$KEYMAP" in
        padlet | vial-baseline) ;;
        *)
            printf 'error: unknown keymap %q\n\n' "$KEYMAP" >&2
            usage >&2
            exit 2
            ;;
    esac
    HEX="$SCRIPT_DIR/out/$BOARD-$KEYMAP.hex"
    WHAT="$BOARD:$KEYMAP"
fi

[[ -f "$HEX" ]] || {
    if [[ "$RESTORE_ORIGINAL" == yes ]]; then
        die "missing $HEX (should be checked into firmware/original/)"
    fi
    die "missing $HEX; build it first with: firmware/build.sh $BOARD $KEYMAP"
}

SIZE="$(hex_size "$HEX")" || die "could not read $HEX"
if ((SIZE > MAX_APP_SIZE)); then
    die "$HEX is $SIZE bytes, over the $MAX_APP_SIZE byte limit"
fi

command -v dfu-programmer >/dev/null ||
    die "dfu-programmer not found (install dfu-programmer)"
command -v lsusb >/dev/null ||
    die "lsusb not found (install usbutils)"

printf '==> %s\n' "$WHAT"
printf '    hex:  %s\n' "$HEX"
printf '    size: %s / %s bytes\n' "$SIZE" "$MAX_APP_SIZE"

printf '\n==> waiting up to %ss for the board in DFU mode (%s)\n' "$DFU_TIMEOUT" "$DFU_VID_PID"
printf '    put the board in DFU mode now: Padlet -> "Reboot to bootloader",\n'
printf '    the bootloader key, or the reset button. No board will be touched\n'
printf '    until it shows up.\n'

deadline=$((SECONDS + DFU_TIMEOUT))
while ! lsusb -d "$DFU_VID_PID" >/dev/null 2>&1; do
    if ((SECONDS >= deadline)); then
        printf '\nerror: no device %s found after %ss; nothing was flashed.\n' \
            "$DFU_VID_PID" "$DFU_TIMEOUT" >&2
        printf 'Check the cable, try another USB port, and re-enter DFU mode.\n' >&2
        exit 1
    fi
    sleep 1
done

printf '==> found %s, flashing\n' "$DFU_VID_PID"
dfu-programmer atmega32u4 erase --force
dfu-programmer atmega32u4 flash "$HEX"
dfu-programmer atmega32u4 launch

cat <<EOF

==> flash complete: $WHAT

Next steps:
  1. The keyboard reconnects as a normal USB device (may take a few seconds).
  2. Open Padlet and import your pre-flash backup:
     Configure (vertical dots) -> Import -> choose the .vil file.
  3. Verify the layer query in Padlet; if the keymap looks empty, the firmware
     is using its compiled-in default keymap.

If the keyboard does not come back, unplug it, hold the reset/bootloader key,
and run:
  firmware/flash.sh --restore-original $BOARD
EOF
