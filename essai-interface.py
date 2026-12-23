#!/usr/bin/env python3
"""Se sert de Studio comme une personne, sous Windows : souris, clavier, vrais fichiers.

Usage : python essai-interface.py <dossier de Studio> <dossier de sortie>
"""
import ctypes, http.server, json, os, pathlib, subprocess, sys, threading, time
from ctypes import wintypes
from PIL import ImageGrab  # pip install pillow

studio, sortie = (pathlib.Path(a).resolve() for a in sys.argv[1:3])
sortie.mkdir(parents=True, exist_ok=True)
donnees = sortie / "donnees"
u = ctypes.windll.user32
u.SetProcessDPIAware()


def attendre(quoi, condition, secondes=20):
    fin = time.time() + secondes
    while time.time() < fin:
        try:
            r = condition()
        except (OSError, ValueError, KeyError, IndexError, TypeError):
            r = None
        if r:
            return r
        time.sleep(0.2)
    capture("echec")
    journal = donnees / "journal.txt"
    print(journal.read_text("utf-8") if journal.exists() else "pas de journal")
    sys.exit(f"ÉCHEC : {quoi}")


def capture(nom):
    ImageGrab.grab().save(sortie / f"{nom}.png")


def cliquer(x, y, vers=None, double=False):
    p = wintypes.POINT(x, y)
    u.ClientToScreen(fenetre, ctypes.byref(p))
    u.SetCursorPos(p.x, p.y); time.sleep(0.15)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05)
    if double:
        u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05)
    if vers:
        for i in range(1, 11):
            u.SetCursorPos(p.x + (vers[0] - x) * i // 10, p.y + (vers[1] - y) * i // 10); time.sleep(0.03)
    u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.3)


def maintenir(x, y, secondes):
    p = wintypes.POINT(x, y)
    u.ClientToScreen(fenetre, ctypes.byref(p))
    u.SetCursorPos(p.x, p.y); time.sleep(0.15)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(secondes)
    u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.3)


def avec_ctrl(x, y):
    u.keybd_event(CTRL, 0, 0, 0); cliquer(x, y); u.keybd_event(CTRL, 0, 2, 0); time.sleep(0.2)


def molette(x, y, crans, ctrl=False):
    p = wintypes.POINT(x, y)
    u.ClientToScreen(fenetre, ctypes.byref(p))
    u.SetCursorPos(p.x, p.y); time.sleep(0.15)
    if ctrl: u.keybd_event(CTRL, 0, 0, 0)
    for _ in range(abs(crans)):
        u.mouse_event(0x0800, 0, 0, (120 if crans > 0 else -120) & 0xFFFFFFFF, 0); time.sleep(0.03)
    if ctrl: u.keybd_event(CTRL, 0, 2, 0)
    time.sleep(0.3)


def touche(*codes):
    for c in codes: u.keybd_event(c, 0, 0, 0)
    for c in reversed(codes): u.keybd_event(c, 0, 2, 0)
    time.sleep(0.3)


CTRL, ENTREE, FIN, SUPPR, ESPACE = 0x11, 0x0D, 0x23, 0x2E, 0x20


def coller(texte):
    subprocess.run("clip", input=texte.encode("utf-16-le"), check=True, shell=True)
    touche(CTRL, ord("A")); touche(CTRL, ord("V"))


def film():
    return json.loads((donnees / "films" / "Film 1.json").read_text("utf-8"))


def ouvrir():
    p = subprocess.Popen([studio / "studio.exe"], env={**os.environ, "STUDIO_DONNEES": str(donnees), "STUDIO_MAJ": "http://127.0.0.1:8123/maj.json"})
    f = attendre("la fenêtre s'ouvre", lambda: u.FindWindowW(None, "Studio"), 40)
    time.sleep(2)
    u.SetForegroundWindow(f)
    return p, f


# Un nom avec espace et accent, comme sur un vrai PC.
clip, video = sortie / "clip été.mp4", sortie / "ma vidéo.mp4"
os.replace("exemple-1.mp4", clip)
servir = lambda *a: http.server.SimpleHTTPRequestHandler(*a, directory="essais/maj")
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", 8123), servir).serve_forever, daemon=True).start()

programme, fenetre = ouvrir()
capture("0-accueil")
assert u.SendMessageW(fenetre, 0x7F, 0, 0) and u.SendMessageW(fenetre, 0x7F, 1, 0), "la fenêtre n'a pas son icône"
cliquer(160, 232)  # nouveau film, Montage
time.sleep(1)
r = wintypes.RECT(); u.GetClientRect(fenetre, ctypes.byref(r))
print("fenêtre", r.right, r.bottom)
capture("1-vide")

touche(CTRL, ord("I")); time.sleep(2)
capture("2-choisir")
coller(str(clip)); touche(ENTREE)
attendre("le clip est importé et enregistré", lambda: len(film()["clips"]) == 1)
attendre("la copie légère est faite", lambda: list((donnees / "copies").glob("*.mp4")), 40)
time.sleep(1); capture("3-importe")

L, H = r.right, r.bottom
# Clic dans la règle, au milieu, puis « Couper ici ».
cliquer(L // 2, H - 262)
cliquer(70, H - 301)
f = attendre("le clip est coupé en deux", lambda: len(film()["clips"]) == 2 and film())
assert f["clips"][0]["duree"] + f["clips"][1]["duree"] == 360, f["clips"]
capture("4-coupe")

cliquer(472, H - 301)  # Ajouter un titre
attendre("le titre est ajouté", lambda: film()["titres"])
coller("Ça marche"); time.sleep(1.5)
capture("5-titre")
assert film()["titres"][0]["texte"] == "Ça marche", film()["titres"]

# Glisse le premier morceau après le second.
avant = [c["id"] for c in film()["clips"]]
cliquer(260, H - 130, vers=(L - 200, H - 130))
attendre("les morceaux ont changé de place", lambda: [c["id"] for c in film()["clips"]] == avant[::-1])
touche(CTRL, ord("Z"))
attendre("Annuler remet l'ordre", lambda: [c["id"] for c in film()["clips"]] == avant)

# Raccourcit le premier morceau par son bord gauche : clic pour le choisir, puis on tire la poignée.
duree = film()["clips"][0]["duree"]
cliquer(260, H - 120)
cliquer(193, H - 120, vers=(293, H - 120))
f = attendre("le morceau est raccourci", lambda: film()["clips"][0]["duree"] < duree and film())
assert f["clips"][0]["depuis"] == duree - f["clips"][0]["duree"], f["clips"]
assert f["titres"][0]["debut"] == f["clips"][0]["duree"], "le titre posé au début du second morceau le suit"
touche(CTRL, ord("Z"))
attendre("Annuler rend le morceau entier", lambda: film()["clips"][0]["duree"] == duree)

# Deux morceaux choisis avec Ctrl, même près d'un bord, s'enlèvent et reviennent ensemble.
cliquer(260, H - 120)
avec_ctrl(round(188 + (L - 200) * 0.92) - 8, H - 120)
touche(SUPPR)
attendre("les deux morceaux sont enlevés", lambda: not film()["clips"])
touche(CTRL, ord("Z"))
attendre("un seul Annuler les remet", lambda: len(film()["clips"]) == 2)

# Copier, coller, puis Échap : plus rien n'est choisi, Suppr n'enlève rien.
cliquer(260, H - 120)
touche(CTRL, ord("C")); touche(CTRL, ord("V"))
attendre("le morceau est collé", lambda: len(film()["clips"]) == 3)
touche(0x1B); touche(SUPPR); time.sleep(1.5); capture("5a-colle")
assert len(film()["clips"]) == 3, "Échap n'a pas désélectionné"
touche(CTRL, ord("Z"))
attendre("Annuler enlève la copie", lambda: len(film()["clips"]) == 2)

# De tout près, on se balade dans le film : la barre de défilement mène à la fin, la molette au début.
molette(L // 2, H - 262, 8, ctrl=True)
cliquer(L // 2, H - 8, vers=(L - 20, H - 8))
cliquer(L // 2, H - 262); cliquer(70, H - 301)
attendre("la barre de défilement mène à la fin", lambda: len(film()["clips"]) == 3 and film()["clips"][-1]["duree"] < 60)
capture("5a-defile")
molette(L // 2, H - 262, 70)
cliquer(L // 2, H - 262); cliquer(70, H - 301)
attendre("la molette ramène au début", lambda: len(film()["clips"]) == 4 and film()["clips"][0]["duree"] < 60)
touche(CTRL, ord("Z")); touche(CTRL, ord("Z"))
attendre("Annuler recolle les morceaux", lambda: len(film()["clips"]) == 2)
cliquer(L - 70, H - 301)  # Tout voir

# Depuis Médias : « Poser ici » à la barre de lecture, puis le fichier glissé au début du film.
cliquer(round(188 + (L - 200) * 0.2), H - 262); cliquer(71, 295)
attendre("le fichier est posé à la barre de lecture", lambda: [c["duree"] == 360 for c in film()["clips"]] == [False, True, False, False])
capture("5a-pose-ici")
touche(CTRL, ord("Z"))
attendre("un seul Annuler l'enlève et recolle le morceau", lambda: len(film()["clips"]) == 2)
cliquer(L - 70, H - 301)
cliquer(71, 195, vers=(200, H - 130))
attendre("le fichier glissé est au début", lambda: [c["duree"] == 360 for c in film()["clips"]] == [True, False, False])
touche(CTRL, ord("Z"))
attendre("Annuler l'enlève", lambda: len(film()["clips"]) == 2)
cliquer(L - 70, H - 301)
# Le petit bouton entre les deux morceaux les mélange.
cliquer(L // 2, H - 118)
attendre("le fondu enchaîné est posé", lambda: film()["clips"][1]["enchaine"] == 30)
time.sleep(0.5); capture("5a-enchaine")
touche(CTRL, ord("Z"))
attendre("Annuler l'enlève aussi", lambda: film()["clips"][1]["enchaine"] == 0)
cliquer(34, 79)  # l'onglet des transitions s'était ouvert
# Vitesse, taille puis place de l'image, sur le premier morceau.
avant = film()
cliquer(L // 4, H - 262); cliquer(260, H - 140)
cliquer(L - 107, 263)
f = attendre("le morceau va deux fois plus vite", lambda: film()["clips"][0]["vitesse"] == 2 and film())
assert abs(f["clips"][0]["duree"] * 2 - avant["clips"][0]["duree"]) <= 1, f["clips"]
assert f["titres"][0]["debut"] == f["clips"][0]["duree"], "le titre suit le morceau d'après"
time.sleep(1); capture("5a-vitesse")
touche(CTRL, ord("Z"))
attendre("Annuler rend la vitesse et la place du titre", lambda: film()["clips"] == avant["clips"] and film()["titres"] == avant["titres"])
cliquer(L - 193, 334, vers=(L - 120, 334))
attendre("l'image est agrandie", lambda: film()["clips"][0]["zoom"] > 1.2)
cliquer(L // 2, 200, vers=(L // 2 - 60, 200))
attendre("l'image suit la souris", lambda: film()["clips"][0]["cadre"][0] > 0.55 and film()["clips"][0]["cadre"][1] == 0.5)
time.sleep(1); capture("5a-cadrage")
touche(CTRL, ord("Z")); touche(CTRL, ord("Z"))
attendre("Annuler remet l'image", lambda: film()["clips"] == avant["clips"])
# « Tout suit » s'arrête d'un clic.
cliquer(L - 417, H - 301)
attendre("plus rien ne suit", lambda: film()["tout_suit"] is False)
time.sleep(0.5); capture("5a-rien-ne-suit")
touche(CTRL, ord("Z"))
attendre("Annuler rend « Tout suit »", lambda: film()["tout_suit"])

# Onglet Éléments : une flèche posée d'un clic, tirée sur l'image, puis glissée dans la timeline ; un filtre et une transition.
cliquer(138, 79)  # l'onglet Éléments
time.sleep(0.5); cliquer(71, 131)  # Formes : le bouton entre deux clips avait ouvert Transitions
cliquer(51, 239)
f = attendre("la flèche est posée", lambda: film()["scenes"] and film())
assert f["scenes"][0]["element"] and f["calques"][0]["forme"] == "fleche", f["scenes"]
time.sleep(1); capture("5b-element")
milieu = (58 + H - 324 - 54) // 2
cliquer(L // 2, milieu, vers=(L // 2 + 70, milieu))
attendre("la flèche suit la souris", lambda: film()["calques"][0]["x"]["base"] > 0.55 and film()["clips"] == avant["clips"])
time.sleep(0.5); capture("5b-element-tire")
touche(CTRL, ord("Z")); touche(CTRL, ord("Z"))
attendre("Annuler l'enlève", lambda: not film()["scenes"] and not film()["calques"])
cliquer(51, 239, vers=(L * 2 // 3, H - 190))
attendre("la flèche glissée tombe dans la timeline", lambda: film()["scenes"] and film()["scenes"][0]["element"] and film()["calques"][0]["debut"] > 100)
time.sleep(0.5); capture("5b-element-glisse")
touche(CTRL, ord("Z"))
attendre("Annuler l'enlève aussi", lambda: not film()["scenes"])
cliquer(197, 175); cliquer(135, 239)
attendre("un clip est plus chaud", lambda: [c["filtre"]["style"] for c in film()["clips"] if c["filtre"]] == ["chaud"])
time.sleep(1); capture("5b-filtre")
touche(CTRL, ord("Z"))
cliquer(72, 175); cliquer(51, 311)
attendre("un clip monte à la place de l'autre", lambda: any(c["enchaine"] and c["transition"] == "monte" for c in film()["clips"]))
time.sleep(0.5); capture("5b-transition")
touche(CTRL, ord("Z"))
attendre("Annuler rend les morceaux", lambda: film()["clips"] == avant["clips"])
cliquer(34, 79)

# Page Motion : un rond, une animation, la souris sur l'image, un losange.
cliquer(643, 27)
cliquer(51, 205)
attendre("le rond est ajouté", lambda: film()["calques"][0]["forme"] == "rond")
cliquer(1292, 217)  # onglet Animation
cliquer(1229, 369)
attendre("il arrive de la gauche", lambda: film()["calques"][0]["entree"]["effet"] == "gauche")
cliquer(1229, 369)
attendre("un second clic enlève l'effet", lambda: film()["calques"][0]["entree"] is None)
cliquer(1229, 369)
attendre("l'effet est remis", lambda: film()["calques"][0]["entree"]["effet"] == "gauche")
time.sleep(4); capture("5b-motion")
milieu = 58 + (H - 54 - min(max(H * 0.34, 200), 310) - 8 - 54) / 2
cliquer(682, round(milieu), vers=(782, round(milieu)))
attendre("le rond suit la souris", lambda: film()["calques"][0]["x"]["base"] > 0.6)
avant_x = film()["calques"][0]["x"]["base"]
touche(0x27)
attendre("la flèche pousse le rond", lambda: 0.001 < film()["calques"][0]["x"]["base"] - avant_x < 0.005)
cliquer(1168, 217)  # onglet Réglages
cliquer(1333, 415)
attendre("un losange est posé", lambda: len(film()["calques"][0]["x"]["cles"]) == 1)
capture("5c-losange")
cliquer(1250, 310)
attendre("le rond devient orange", lambda: film()["calques"][0]["couleur"] == [242, 84, 45])

# Un agent travaille sur le film pendant qu'il est ouvert.
env = {**os.environ, "STUDIO_DONNEES": str(donnees)}
def agent(*a):
    r = subprocess.run([studio / "studio-cli.exe", *a], env=env, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return r.stdout.split("\n")
texte = agent("faire", "Film 1", json.dumps({"action": "ajouter_calque", "debut": 0, "forme": "texte"}))[0]
assert [c["id"] for c in film()["calques"]][-1] == int(texte), "déjà enregistré par Studio"
agent("faire", "Film 1", json.dumps({"action": "animer_calque", "id": int(texte), "moment": "entree", "effet": "mots"}))
agent("voir", "Film 1", str(sortie / "agent"), "60")
capture("5d-agent")
cliquer(200, H - 40)  # la liste, pour quitter les champs
touche(CTRL, ord("Z")); touche(CTRL, ord("Z"))
attendre("Annuler enlève ce que l'agent a fait", lambda: len(film()["calques"]) == 1)
# Supprimer la scène, puis la remettre.
cliquer(394, round(H - min(max(H * 0.34, 200), 310) + 27))
time.sleep(0.8); capture("5d-supprimer-la-scene")
# Un clic, ou lâcher trop tôt, ne supprime rien.
bouton = (L // 2 - 110, H // 2 + 56)
cliquer(*bouton); maintenir(*bouton, 1.5); time.sleep(1)
assert film()["scenes"], "un appui court a supprimé la scène"
maintenir(*bouton, 3.6)
attendre("la scène est supprimée", lambda: not film()["scenes"] and not film()["calques"])
time.sleep(0.5); capture("5d-scene-supprimee")
touche(CTRL, ord("Z"))
attendre("Annuler remet la scène", lambda: len(film()["scenes"]) == 1 and len(film()["calques"]) == 1)
# La poser dans le montage, puis l'en retirer.
assert film()["scenes"][0]["rangee"], "une scène neuve attend dans Médias"
cliquer(525, round(H - min(max(H * 0.34, 200), 310) + 27))
attendre("la scène est posée", lambda: not film()["scenes"][0]["rangee"])
time.sleep(0.5); capture("5d-scene-posee")
touche(CTRL, ord("Z"))
attendre("Annuler la range", lambda: film()["scenes"][0]["rangee"])
cliquer(753, 27)  # page IA : aucun assistant sur cette machine
time.sleep(3); capture("5d-ia")
cliquer(533, 27)
time.sleep(0.5)
# Tirer les bords des zones, puis revenir au départ par un double-clic.
gouts = lambda: json.loads((donnees / "gouts.json").read_text("utf-8"))
cliquer(272, 200, vers=(352, 200))
attendre("la colonne de gauche est plus large", lambda: gouts()["gauche"] > 330)
cliquer(L // 2, H - 324, vers=(L // 2, H - 374))
attendre("la timeline est plus haute", lambda: gouts()["bas"] > 1.1)
time.sleep(0.5); capture("5d-zones")
large, haut = gouts()["gauche"], round((gouts()["bas"] - 1) * 214)
cliquer(round(large) + 2, 200, double=True)
attendre("la colonne revient à sa taille", lambda: gouts()["gauche"] == 270)
cliquer(L // 2, H - 324 - haut, double=True)
attendre("la timeline revient à sa taille", lambda: gouts()["bas"] == 1)
time.sleep(0.5); capture("5e-scene-dans-le-montage")
cliquer(L // 2, H - 262)

touche(0x24)  # Début
touche(ESPACE); time.sleep(2.5); capture("6-lecture"); touche(ESPACE)

# Garder une version : la fenêtre attend déjà un nom, Entrée la garde.
cliquer(318, 27); time.sleep(0.8)
coller("Avant l'export"); touche(ENTREE)
attendre("la version est gardée", lambda: [v.name for v in (donnees / "versions/Film 1").iterdir() if v.name.endswith(" Avant l'export v.json")])
time.sleep(0.5); capture("6b-versions"); touche(0x1B); time.sleep(0.5)
cliquer(L - 213, 27); time.sleep(0.8); capture("6c-parametres")
# Un plugin livré : on lit ce qu'il fait, on l'accepte, et son bouton crée une scène.
cliquer(628, H // 2 + 164); time.sleep(0.8); capture("6d-plugins")
cliquer(887, H // 2 + 41); time.sleep(0.8); capture("6e-accepter")
assert not (donnees / "plugins").exists(), "rien n'est installé avant l'accord"
cliquer(482, H // 2 + 148)
attendre("le plugin est installé", lambda: json.loads((donnees / "plugins/etat.json").read_text("utf-8"))["generique"]["actif"])
time.sleep(0.5); capture("6f-installe"); touche(0x1B); time.sleep(0.5)
cliquer(236, 79); time.sleep(2); capture("6g-onglet")
molette(135, 232, -20); time.sleep(0.5)
cliquer(135, 334)
attendre("le plugin a créé son générique", lambda: film()["scenes"][-1]["nom"] == "Générique" and film()["scenes"][-1]["rangee"])
capture("6h-generique")
touche(CTRL, ord("Z"))
attendre("un seul Annuler l'enlève", lambda: len(film()["scenes"]) == 1 and len(film()["calques"]) == 1)
cliquer(34, 79); time.sleep(0.5)

cliquer(L - 68, 27); time.sleep(1); capture("7-exporter")
cliquer(L // 2, H // 2 + 109); time.sleep(2); capture("8-enregistrer")
coller(str(video)); touche(ENTREE)
# Fermer pendant l'export demande confirmation, et n'arrête rien.
time.sleep(0.7); u.PostMessageW(fenetre, 0x10, 0, 0)
time.sleep(1); capture("8b-fermer-pendant-l-export")
assert programme.poll() is None, "Studio s'est fermé pendant l'export"
attendre("la vidéo est exportée", video.exists, 60)
time.sleep(1); capture("9-fini")
infos = json.loads(subprocess.run([studio / "outils/ffprobe.exe", "-v", "error", "-of", "json", "-show_streams", video], capture_output=True, check=True).stdout)
v = infos["streams"][0]
assert (v["width"], v["height"], int(v["nb_frames"])) == (1920, 1080, 360), v

touche(0x1B); time.sleep(0.5)
cliquer(L - 157, 27); time.sleep(0.8); capture("9b-aide")
cliquer(L // 2 - 221, H // 2 + 249)
diagnostic = donnees / "diagnostic-studio.txt"
attendre("le diagnostic est créé", diagnostic.exists)
print(diagnostic.read_text("utf-8")[:900])
time.sleep(2); capture("9c-diagnostic")

# Fermer installe la mise à jour, et le film est toujours là après.
u.PostMessageW(fenetre, 0x10, 0, 0)
programme.wait(20)
assert (studio / "essai-maj.txt").exists(), (donnees / "journal.txt").read_text("utf-8")
programme, fenetre = ouvrir()
time.sleep(2); capture("10-rouvert")
# Supprimer le film depuis l'accueil, puis le remettre.
fichier = donnees / "films/Film 1.json"
capture("10a-accueil")
cliquer(644, 302); time.sleep(0.8); capture("10b-supprimer")  # la corbeille du premier film
bouton = (L // 2 - 110, H // 2 + 56)
cliquer(*bouton); time.sleep(1)
assert fichier.exists(), "un clic a supprimé le film"
maintenir(*bouton, 3.6)
attendre("le film est dans la corbeille", lambda: not fichier.exists() and list((donnees / "corbeille").iterdir()))
time.sleep(0.5); capture("10c-supprime")
cliquer(L - 97, 97)  # « Le remettre »
attendre("le film est revenu", fichier.exists)
time.sleep(0.5)
# La vidéo d'origine a changé de dossier : on la retrouve.
ailleurs = sortie / "déplacé" / clip.name
ailleurs.parent.mkdir()
clip.rename(ailleurs)
cliquer(460, 150)
time.sleep(2); capture("11-introuvable")
assert len(film()["clips"]) == 2
cliquer(L - 456, 105); time.sleep(0.5); capture("11-message-ferme")  # « D'accord », sur l'image
cliquer(260, H - 120)  # le morceau : ses réglages proposent « Retrouver »
time.sleep(0.5); capture("11a-reglages")
cliquer(L - 138, 172); time.sleep(2); capture("11b-retrouver")
coller(str(ailleurs)); touche(ENTREE)
attendre("le fichier est retrouvé", lambda: film()["medias"][0]["chemin"] == str(ailleurs))
time.sleep(1); capture("11c-retrouve")
assert len(list((donnees / "copies").glob("*.mp4"))) == 1, "la copie légère resservie"
u.PostMessageW(fenetre, 0x10, 0, 0)
programme.wait(20)
assert not list((donnees / "copies").glob("*.partiel")) and not list(sortie.glob("*temporaire*"))
attendre("aucun ffmpeg n'est laissé", lambda: "ffmpeg.exe" not in subprocess.run("tasklist", capture_output=True, text=True, errors="replace").stdout)
print((donnees / "journal.txt").read_text("utf-8"))
print("interface vérifiée")
