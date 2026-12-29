#!/bin/bash
# Build Noodle on a Mac, from source, into Noodle.app in your Applications folder.
#
# For when GitHub's Mac machines don't build it. Works on Intel and Apple-silicon Macs
# (macOS 11 and later, including Ventura on older Macs patched with OpenCore Legacy Patcher).
#
# One command, in Terminal:
#   curl -fsSL https://raw.githubusercontent.com/fancy-butler/noodle/main/tools/build-mac.sh | bash
#
# Run it again any time to update: it pulls the latest and rebuilds.
# The first run takes a while (installing Rust, then compiling); later ones are quicker.
set -euo pipefail

say() { printf '\n\033[1;33m▸ %s\033[0m\n' "$*"; }

if [ "$(uname)" != "Darwin" ]; then
  echo "This is for macOS." >&2
  exit 1
fi

# 1. Apple's command-line tools (the compiler, git)
if ! xcode-select -p >/dev/null 2>&1; then
  say "Installing Apple's command-line tools — click Install in the window that opens, then run this again."
  xcode-select --install || true
  exit 0
fi

# 2. Rust
if ! command -v cargo >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/cargo" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
  else
    say "Installing Rust (rustup.rs)"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    export PATH="$HOME/.cargo/bin:$PATH"
  fi
fi
rustup update stable >/dev/null 2>&1 || true

# 3. The source
SRC="${NOODLE_SRC:-$HOME/noodle-src}"
if [ -d "$SRC/.git" ]; then
  say "Getting the latest Noodle"
  git -C "$SRC" pull --ff-only
else
  say "Downloading Noodle's source to $SRC"
  git clone --depth 1 https://github.com/fancy-butler/noodle.git "$SRC"
fi
cd "$SRC"
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

# 4. Build (for this Mac's own processor)
say "Building Noodle $VER (this is the long part)"
cargo build --release

# 5. Noodle.app
say "Making Noodle.app"
APP="$SRC/dist/Noodle.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/noodle "$APP/Contents/MacOS/noodle"
sed "s/VERSION/$VER/g" packaging/Info.plist > "$APP/Contents/Info.plist"
cp LICENSE README.md "$APP/Contents/Resources/"
ICONSET="$(mktemp -d)/noodle.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/noodle-icon-1024.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d assets/noodle-icon-1024.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/noodle.icns"
# signed for this Mac only (no Apple developer account needed)
codesign --force --deep -s - "$APP"

# 6. Into Applications (yours, if the shared one isn't writable)
DEST=/Applications
[ -w "$DEST" ] || DEST="$HOME/Applications"
mkdir -p "$DEST"
rm -rf "$DEST/Noodle.app"
cp -R "$APP" "$DEST/"
say "Done: Noodle $VER is in $DEST. Opening it…"
echo "(No sounds yet on a fresh install? Press \"Get sounds\" at the top: it downloads a free piano-and-everything bank.)"
open "$DEST/Noodle.app"
