#!/usr/bin/env bash
# Build Vial firmware for the sporewoh minipeg48 / kowgary16 from the author's
# pinned fork, entirely inside Docker. Never flashes anything.
#
# Usage: firmware/build.sh <board> [keymap]
#   board:  minipeg48 | kowgary16
#   keymap: padlet (default) | vial-baseline
#
# Output: firmware/out/<board>-<keymap>.hex
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

REPO_URL="https://github.com/ChrisChrisLoLo/vial-qmk.git"
PINNED_COMMIT="9a07d56eb8a259b32747f429a2de8a89826ccdc2"
IMAGE="${QMK_IMAGE:-qmkfm/qmk_cli}"

WORK_DIR="$SCRIPT_DIR/.work"
TREE="$WORK_DIR/vial-qmk"
OVERLAY="$SCRIPT_DIR/keyboards"
OUT_DIR="$SCRIPT_DIR/out"
PATCH_DIR="$SCRIPT_DIR/patches"

MAX_APP_SIZE=28672 # atmega32u4 with atmel-dfu (0x7000 bootloader)

usage() {
    cat <<EOF
Usage: $(basename "$0") <board> [keymap]

  board   minipeg48 | kowgary16
  keymap  padlet (default) | vial-baseline

Builds inside Docker ($IMAGE) and writes
firmware/out/<board>-<keymap>.hex. Nothing is flashed.
EOF
}

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

if [[ $# -lt 1 || $# -gt 2 ]]; then
    usage >&2
    exit 2
fi

BOARD="$1"
KEYMAP="${2:-padlet}"

case "$BOARD" in
    minipeg48 | kowgary16) ;;
    *)
        printf 'error: unknown board %q\n\n' "$BOARD" >&2
        usage >&2
        exit 2
        ;;
esac

case "$KEYMAP" in
    padlet | vial-baseline) ;;
    *)
        printf 'error: unknown keymap %q\n\n' "$KEYMAP" >&2
        usage >&2
        exit 2
        ;;
esac

[[ -d "$OVERLAY/sporewoh/$BOARD/keymaps/$KEYMAP" ]] ||
    die "no keymap sources at firmware/keyboards/sporewoh/$BOARD/keymaps/$KEYMAP"

command -v docker >/dev/null || die "docker not found"
command -v git >/dev/null || die "git not found"
command -v rsync >/dev/null || die "rsync not found"
command -v python3 >/dev/null || die "python3 not found"

# --- source tree -------------------------------------------------------------

if [[ ! -d "$TREE/.git" ]]; then
    if [[ -e "$TREE" ]]; then
        die "$TREE exists but is not a git clone; remove it and re-run"
    fi
    printf '==> cloning %s@%s into %s\n' "$REPO_URL" "${PINNED_COMMIT:0:12}" "$TREE"
    mkdir -p "$TREE"
    git -C "$TREE" init -q
    git -C "$TREE" remote add origin "$REPO_URL"
    git -C "$TREE" fetch --depth 1 origin "$PINNED_COMMIT"
    git -C "$TREE" checkout -q FETCH_HEAD
fi

if ! git -C "$TREE" cat-file -e "$PINNED_COMMIT^{commit}" 2>/dev/null; then
    printf '==> fetching pinned commit %s\n' "${PINNED_COMMIT:0:12}"
    git -C "$TREE" fetch --depth 1 origin "$PINNED_COMMIT"
fi

if [[ "$(git -C "$TREE" rev-parse HEAD)" != "$PINNED_COMMIT" ]]; then
    printf '==> checking out pinned commit %s\n' "${PINNED_COMMIT:0:12}"
    git -C "$TREE" checkout -q "$PINNED_COMMIT"
fi

HEAD_SHA="$(git -C "$TREE" rev-parse HEAD)"
[[ "$HEAD_SHA" == "$PINNED_COMMIT" ]] ||
    die "$TREE is at $HEAD_SHA, expected $PINNED_COMMIT"

# --- compatibility patch -----------------------------------------------------
# The fork is from 2023 and its build tooling uses ast.Num, removed in
# Python 3.12; the current qmkfm/qmk_cli image ships Python 3.14.

PATCH_FILE="$PATCH_DIR/0001-python312-ast-constant.patch"
[[ -f "$PATCH_FILE" ]] || die "missing $PATCH_FILE"

if git -C "$TREE" apply --reverse --check "$PATCH_FILE" >/dev/null 2>&1; then
    : # already applied
elif git -C "$TREE" apply --check "$PATCH_FILE" >/dev/null 2>&1; then
    printf '==> applying %s\n' "$(basename "$PATCH_FILE")"
    git -C "$TREE" apply "$PATCH_FILE"
else
    die "cannot apply $(basename "$PATCH_FILE") (tree has unexpected local changes)"
fi

# --- keymap overlay ----------------------------------------------------------

printf '==> overlaying keymap %s/%s\n' "$BOARD" "$KEYMAP"
rsync -a --delete \
    "$OVERLAY/sporewoh/$BOARD/keymaps/$KEYMAP/" \
    "$TREE/keyboards/sporewoh/$BOARD/keymaps/$KEYMAP/"

# --- build -------------------------------------------------------------------

HEX_NAME="sporewoh_${BOARD}_${KEYMAP}.hex"
HEX_SRC="$TREE/$HEX_NAME"
rm -f "$HEX_SRC"

IMAGE_DIGEST="$(docker image inspect --format '{{if .RepoDigests}}{{index .RepoDigests 0}}{{else}}{{.Id}}{{end}}' "$IMAGE" 2>/dev/null || true)"
[[ -n "$IMAGE_DIGEST" ]] || IMAGE_DIGEST="$IMAGE (local image)"

printf '==> building sporewoh/%s:%s with %s\n' "$BOARD" "$KEYMAP" "$IMAGE_DIGEST"

docker run --rm \
    --user "$(id -u):$(id -g)" \
    -e HOME=/tmp \
    -v "$TREE":/qmk_firmware \
    -w /qmk_firmware \
    "$IMAGE" \
    bash -c '
        set -euo pipefail
        # The image ships the qmk CLI without the python dependencies; the make
        # system needs them for generate-rules-mk / generate-version-h.
        python3 -m pip install -q --no-warn-script-location --target /tmp/qmkdeps -r requirements.txt
        # Only the AVR submodules are needed; "make git-submodule" would drag in
        # ChibiOS, pico-sdk and LVGL as well.
        git submodule update --init --depth 1 lib/lufa lib/printf
        export PYTHONPATH=/tmp/qmkdeps
        # SKIP_GIT avoids "qmk git-submodule --sync", which would clone every
        # submodule, and keeps version.h deterministic.
        make SKIP_GIT=yes "sporewoh/${1}:${2}"
    ' _ "$BOARD" "$KEYMAP"

[[ -f "$HEX_SRC" ]] || die "build finished but $HEX_NAME was not produced"

# --- size check --------------------------------------------------------------

APP_SIZE="$(python3 - "$HEX_SRC" <<'PY'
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
)" || die "could not determine firmware size"

mkdir -p "$OUT_DIR"
OUT_HEX="$OUT_DIR/$BOARD-$KEYMAP.hex"
cp -f "$HEX_SRC" "$OUT_HEX"

case "$BOARD" in
    minipeg48) PUBLISHED=26924 ;;
    kowgary16) PUBLISHED=27518 ;;
esac

printf '\n==> %s:%s\n' "$BOARD" "$KEYMAP"
printf '    hex:        %s\n' "$OUT_HEX"
printf '    size:       %s / %s bytes (%s free)\n' \
    "$APP_SIZE" "$MAX_APP_SIZE" "$((MAX_APP_SIZE - APP_SIZE))"
printf '    published:  %s bytes (delta %+d)\n' "$PUBLISHED" "$((APP_SIZE - PUBLISHED))"

if ((APP_SIZE > MAX_APP_SIZE)); then
    printf '\nerror: firmware is %s bytes, %s over the %s byte limit.\n' \
        "$APP_SIZE" "$((APP_SIZE - MAX_APP_SIZE))" "$MAX_APP_SIZE" >&2
    printf 'Do not flash this hex. Shrink the keymap/features first.\n' >&2
    exit 1
fi

printf '\nOK: hex fits. Flash with: firmware/flash.sh %s %s\n' "$BOARD" "$KEYMAP"
