# Dans un Ubuntu neuf, en administrateur : installation, lancement, désinstallation.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive HOME=/root
apt-get update -qq
# Sans les paquets conseillés : une dépendance oubliée se voit.
apt-get install -y -qq --no-install-recommends ./studio.deb > /dev/null
test -s /usr/share/icons/hicolor/48x48/apps/fr.studio.montage.png
prog=/opt/studio-montage
if ldd $prog/studio $prog/studio-cli $prog/outils/ffmpeg $prog/outils/whisper/whisper-cli | grep 'not found'; then exit 1; fi
studio-cli nouveau essai
studio-cli importer essai /neuf/exemple.mp4
test -s "$HOME/.local/share/Studio/films/essai.json"
apt-get install -y -qq --no-install-recommends xvfb xauth > /dev/null
xvfb-run -a -s '-screen 0 1366x768x24' studio --essai 8 --rapport /tmp/fenetre.json /neuf/exemple.mp4
cat /tmp/fenetre.json
grep -Eq '"erreur": ?null' /tmp/fenetre.json
apt-get purge -y -qq studio-montage > /dev/null
test ! -e /opt/studio-montage
test ! -e /usr/share/applications/fr.studio.montage.desktop
test -s "$HOME/.local/share/Studio/films/essai.json"
echo 'studio.deb : installé, lancé, enlevé, film gardé.'
