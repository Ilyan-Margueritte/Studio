#!/bin/sh
# Fabrique studio.deb à partir du dossier « Studio » du paquet Linux.
# Usage : sh emballage/deb.sh <dossier Studio> <version> <studio.deb>
set -eu
source=$1 version=$2 sortie=$3
racine=$(mktemp -d)
trap 'rm -rf "$racine"' EXIT
prog=$racine/opt/studio-montage
mkdir -p "$prog" "$racine/usr/bin" "$racine/usr/share/applications" "$racine/DEBIAN"
for f in studio studio-cli outils agent LICENCES.md NOTICE.txt; do cp -a "$source/$f" "$prog"; done
ln -s /opt/studio-montage/studio "$racine/usr/bin/studio"
ln -s /opt/studio-montage/studio-cli "$racine/usr/bin/studio-cli"
sed 's|^Exec=.*|Exec=/opt/studio-montage/studio|' "$source/fr.studio.montage.desktop" > "$racine/usr/share/applications/fr.studio.montage.desktop"
for t in 16 24 32 48 64 128 256 512; do
  d=$racine/usr/share/icons/hicolor/${t}x$t/apps
  mkdir -p "$d"
  "$source/outils/ffmpeg" -v error -i crates/app/icone/studio.png -vf "scale=$t:$t:flags=lanczos" "$d/fr.studio.montage.png"
done
chmod -R u=rwX,go=rX "$racine"
# Studio ouvre lui-même ses bibliothèques d'affichage : ldd ne les voit pas, elles sont listées à la main.
# curl sert aux sons, à l'écoute et à l'annonce des nouvelles versions.
cat > "$racine/DEBIAN/control" <<FIN
Package: studio-montage
Version: $version
Architecture: amd64
Maintainer: Studio <noreply@github.com>
Section: video
Priority: optional
Installed-Size: $(du -sk "$racine/opt" | cut -f1)
Depends: libc6 (>= 2.39), libstdc++6, libgomp1, libasound2t64 | libasound2, libfontconfig1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, hicolor-icon-theme, curl
Recommends: libvulkan1, mesa-vulkan-drivers, xdg-utils, xdg-desktop-portal-gnome | xdg-desktop-portal-gtk
Homepage: https://ilyan-margueritte.github.io/Studio/
Description: Montage vidéo et animations, en français
 Couper, titrer, animer et exporter des vidéos. Vos films restent dans
 votre dossier personnel, même après une désinstallation.
FIN
dpkg-deb --root-owner-group --build "$racine" "$sortie"
