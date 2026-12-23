#!/bin/sh
# Ajoute Studio au menu des applications, avec son icône, pour vous seulement.
# Pour l'enlever : ./ajouter-au-menu.sh enlever
set -eu
ici=$(cd "$(dirname "$0")" && pwd)
donnees=${XDG_DATA_HOME:-$HOME/.local/share}
menu=$donnees/applications/fr.studio.montage.desktop
icone=$donnees/icons/hicolor/256x256/apps/fr.studio.montage.png

if [ "${1:-}" = enlever ]; then
  rm -f "$menu" "$icone"
  echo "Studio n'est plus dans le menu. Vos films sont gardés."
  exit
fi

# Dans un fichier .desktop, ces signes ont un sens spécial.
# shortcut: GNOME ne lance pas un programme rangé dans un dossier dont le nom contient « % », à revoir si quelqu'un le signale.
chemin=$(printf '%s' "$ici/studio" | sed 's/[\\"`$]/\\\\&/g; s/%/%%/g')
mkdir -p "$(dirname "$menu")" "$(dirname "$icone")"
cp "$ici/studio.png" "$icone"
{
  grep -v '^Exec=' "$ici/fr.studio.montage.desktop"
  printf 'Exec="%s"\n' "$chemin"
} > "$menu"
update-desktop-database "$donnees/applications" 2>/dev/null || true
echo "C'est fait : cherchez « Studio » dans vos applications."
echo "Si vous déplacez ce dossier, relancez ce programme."
