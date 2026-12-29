#!/bin/sh
# Fabrique le .deb et l'archive portable dans dist/, après `cargo build --release`.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
binary=target/release/combat
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p dist

root=$work/deb
install -Dm755 "$binary" "$root/usr/bin/combat-dnd"
install -Dm644 packaging/combat-dnd.desktop "$root/usr/share/applications/combat-dnd.desktop"
install -Dm644 assets/icon.png "$root/usr/share/icons/hicolor/256x256/apps/combat-dnd.png"
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: combat-dnd
Version: $version
Architecture: amd64
Maintainer: simon-jf-diaz <104357285+simon-jf-diaz@users.noreply.github.com>
Section: games
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libgl1, libegl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Homepage: https://github.com/simon-jf-diaz/combat-dnd
Description: Suivi des combats pour Donjons & Dragons 5e
 Initiative, points de vie, états et jets contre la mort.
EOF
chmod -R u=rwX,go=rX "$root"
dpkg-deb --root-owner-group --build "$root" "dist/combat-dnd-$version-linux-amd64.deb"

install -Dm755 "$binary" "$work/combat-dnd/combat-dnd"
install -m644 README.md "$work/combat-dnd/"
tar -C "$work" --owner=0 --group=0 -czf "dist/combat-dnd-$version-linux-portable.tar.gz" combat-dnd
