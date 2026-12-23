#!/usr/bin/env python3
"""Fabrique des fichiers, monte un film avec studio-cli, l'exporte et vérifie le MP4 obtenu.

Usage : python3 essai-export.py <dossier de studio-cli> <dossier de sortie>
ffmpeg et ffprobe sont pris dans <dossier de studio-cli>/outils.
"""
import array, json, os, pathlib, subprocess, sys, time

programmes, sortie = (pathlib.Path(a).resolve() for a in sys.argv[1:3])
sortie.mkdir(parents=True, exist_ok=True)
exe = ".exe" if sys.platform == "win32" else ""


def lancer(*args):
    r = subprocess.run([str(a) for a in args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8", errors="replace")
    if r.returncode:
        sys.exit(f"Échec : {args}\n{r.stdout}\n{r.stderr}")
    return r.stdout.strip()


def ffmpeg(*args):
    return lancer(programmes / "outils" / f"ffmpeg{exe}", "-v", "error", "-y", *args)


def cli(*args):
    return lancer(programmes / f"studio-cli{exe}", *args)


def sonder(f):
    return json.loads(lancer(programmes / "outils" / f"ffprobe{exe}", "-v", "error", "-of", "json", "-count_frames",
                             "-show_streams", "-show_format", f))


# Un nom avec espace et accent, comme sur un vrai PC.
paysage, vertical, photo, musique = (sortie / n for n in ("clip été 1.mp4", "vertical.mp4", "photo.png", "musique.wav"))
h264 = ("-c:v", "libopenh264", "-b:v", "8M", "-pix_fmt", "yuv420p")
ffmpeg("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=3", "-f", "lavfi", "-i", "sine=f=440:d=3", *h264, "-c:a", "aac", paysage)
ffmpeg("-f", "lavfi", "-i", "smptehdbars=s=1080x1920:r=25:d=2", *h264, vertical)
ffmpeg("-f", "lavfi", "-i", "color=orange:s=801x601:d=1", "-frames:v", "1", photo)
ffmpeg("-f", "lavfi", "-i", "sine=f=220:d=10", musique)

infos = {f.name: cli("infos", f) for f in (paysage, vertical, photo, musique)}
print("\n".join(infos.values()))
assert "son: true } vignettes=2 volumes=3" in infos[paysage.name]
assert "son: false } vignettes=1 volumes=0" in infos[vertical.name]
assert "image_fixe: true" in infos[photo.name] and "vignettes=1" in infos[photo.name]
assert "video: false, son: true } vignettes=0 volumes=100" in infos[musique.name]

copie = sortie / "copie.mp4"
assert "vignettes=2 " in cli("copie", paysage, copie)
assert [sonder(copie)["streams"][0][k] for k in ("width", "height", "nb_read_frames")] == [960, 540, "90"]

for nom, taille, *option in (("paysage", (1920, 1080)), ("vertical-9x16", (1080, 1920), "vertical")):
    projet, video = sortie / f"{nom}.json", sortie / f"{nom}.mp4"
    cli("nouveau", projet, *option)
    cli("importer", projet, paysage, vertical, photo, musique)
    p = json.loads(projet.read_text("utf-8"))
    clips = [c["id"] for c in p["clips"]]
    cli("faire", projet, *(json.dumps(a) for a in (
        {"action": "couper", "image": 45},
        {"action": "regler_clip", "id": clips[1], "zoom": 0.4, "lumiere": 1.3},
        {"action": "ajouter_titre", "debut": 0, "texte": "Été à la mer", "style": "grand"},
        {"action": "ajouter_titre", "debut": 60, "texte": "Un bandeau", "style": "bandeau"},
        {"action": "ajouter_calque", "debut": 80, "forme": "rond"},
    )))
    rond = json.loads(cli("lire", projet))["calques"][0]["id"]
    cli("faire", projet, *(json.dumps(a) for a in (
        {"action": "animer_calque", "id": rond, "moment": "entree", "effet": "rebondit"},
        {"action": "regler_calque", "id": rond, "propriete": "x", "valeur": 0.2, "image": 100},
        {"action": "regler_calque", "id": rond, "propriete": "x", "valeur": 0.8, "image": 140},
    )))
    # Une photo avec sa transparence, posée dans un calque.
    decoupe = sortie / "découpe.png"
    ffmpeg("-f", "lavfi", "-i", "color=red@0.6:s=600x300,format=rgba", "-frames:v", 1, decoupe)
    cli("photo", projet, decoupe, 90)
    assert json.loads(cli("lire", projet))["medias"][-1]["proportion"] == 2
    print("redessiner :", cli("mesurer", projet, 110))
    avant = projet.read_bytes()
    r = subprocess.run([programmes / f"studio-cli{exe}", "faire", projet, json.dumps({"action": "supprimer", "id": rond}), '{"action": "supprimer", "id": 999}'], capture_output=True)
    assert r.returncode and projet.read_bytes() == avant, "une liste d'actions se fait en entier ou pas du tout"
    vues = cli("voir", projet, sortie / nom, 100, 120, 140).splitlines()
    assert len(vues) == 3 and [sonder(vues[1])["streams"][0][k] for k in ("width", "height")] == [taille[0] // 2, taille[1] // 2]
    images = sum(c["duree"] for c in json.loads(projet.read_text("utf-8"))["clips"])
    print(nom, cli("exporter", projet, video))
    s = sonder(video)
    v, a = (next(x for x in s["streams"] if x["codec_type"] == t) for t in ("video", "audio"))
    assert (v["codec_name"], a["codec_name"]) == ("h264", "aac")
    assert (v["width"], v["height"]) == taille and v["pix_fmt"] == "yuv420p" and v["avg_frame_rate"] == "30/1"
    assert int(v["nb_read_frames"]) == images, (v["nb_read_frames"], images)
    assert abs(float(a["duration"]) - images / 30) < 0.1, (a["duration"], images)
    assert "fort=0.0" not in cli("infos", video), "le film est muet"
    for t in (1.0, 2.8, 4.0, 6.0):
        ffmpeg("-ss", t, "-i", video, "-frames:v", "1", "-vf", "scale=-2:480", sortie / f"{nom}-{t}.png")
    assert not list(sortie.glob("*temporaire*"))
# Les bruitages : chacun posé dans un film, relu par ffmpeg, et dessiné pour être regardé.
os.environ["STUDIO_DONNEES"] = str(sortie / "donnees")
(sortie / "donnees").mkdir(exist_ok=True)
(sortie / "sons").mkdir(exist_ok=True)
projet = sortie / "bruitages.json"
cli("nouveau", projet)
cles = [l.split()[0] for l in cli("bruitages").splitlines()]
for i, cle in enumerate(cles):
    cli("bruitage", projet, cle, i * 90)
cli("bruitage", projet, "pop", 10, "hauteur=1.5", "variante=2")
# Le plus court du recueil en ligne : 18 millièmes de seconde, complétés par du silence.
assert "Cran" in cli("sons-en-ligne", "compteur")
cli("son-en-ligne", projet, "Cran", 30)
p = json.loads(projet.read_text("utf-8"))
assert len(p["medias"]) == len(p["musiques"]) == len(cles) + 2 and all(m["piste"] == "sons" for m in p["musiques"])
for m in p["medias"]:
    f = pathlib.Path(m["chemin"])
    s = sonder(f)
    assert abs(float(s["format"]["duration"]) * 30 - m["duree"]) < 0.01, (f.name, s["format"], m["duree"])
    assert "fort=0.00" not in cli("infos", f), f"{f.name} est muet"
    ffmpeg("-i", f, "-lavfi", "showspectrumpic=s=480x240:legend=0:scale=log:fscale=log", sortie / "sons" / f"{f.stem}.png")
assert not [f for f in (sortie / "donnees").rglob("*") if f.suffix in (".partiel", ".nouveau")]
print(len(p["medias"]), "bruitages vérifiés")
# Vingt calques animés à la fois : le dessin doit rester loin des 33 ms d'une image.
charge = sortie / "chargé.json"
cli("nouveau", charge)
formes = ("texte", "anneau", "cadre", "coeur", "bulle", "hexagone", "trait", "rond", "etoile", "fond")
cli("faire", charge, *(json.dumps({"action": "ajouter_calque", "debut": 0, "forme": f}) for f in ("fond",) + formes[:-1] * 2 + ("texte",)))
calques = json.loads(cli("lire", charge))["calques"]
assert len(calques) == 20 and len({(c["debut"], c["duree"]) for c in calques}) == 1
for effets in (("eparpille", "vague"), ("curseur", "secoue"), ("compteur", "battement"), ("devoile", "berce"), ("gelatine", "va_et_vient")):
    cli("faire", charge, *(json.dumps({"action": "animer_calque", "id": c["id"], "moment": m, "effet": e, "duree": 60 if m == "entree" else None})
                           for c in calques for m, e in zip(("entree", "continu"), effets)))
    temps = cli("mesurer", charge, 30)
    print("vingt calques", *effets, ":", temps)
    assert float(temps.split("suivantes ")[1].split(" ms")[0]) < 33, temps

# Un fichier disparu : seul un fichier utile compte. Déplacé, il se retrouve avec son voisin.
ici, ailleurs = sortie / "ici", sortie / "là-bas"
ici.mkdir(exist_ok=True); ailleurs.mkdir(exist_ok=True)
for f in (paysage, musique):
    (ici / f.name).write_bytes(f.read_bytes())
projet, video = sortie / "déplacé.json", sortie / "déplacé.mp4"
cli("nouveau", projet)
cli("importer", projet, ici / paysage.name, ici / musique.name)
for f in (paysage, musique):
    (ici / f.name).replace(ailleurs / f.name)
lire = lambda: json.loads(cli("lire", projet))
dit = cli("exporter", projet, video)
assert f"illisible : {paysage.name}" in dit and f"illisible : {musique.name}" in dit, dit
cli("retrouver", projet, lire()["medias"][0]["id"], ailleurs / paysage.name)
assert [m["chemin"] for m in lire()["medias"]] == [str(ailleurs / f.name) for f in (paysage, musique)], lire()["medias"]
dit = cli("exporter", projet, video)
assert "illisible" not in dit, dit

# Une vidéo coupée en route : la vidéo se fait, et son nom est dit.
entiere, coupee = sortie / "entière.mp4", ailleurs / paysage.name
ffmpeg("-i", paysage, "-c", "copy", "-movflags", "+faststart", entiere)
octets = entiere.read_bytes()
coupee.write_bytes(octets[: len(octets) // 2])
dit = cli("exporter", projet, video)
print(dit)
assert f"illisible : {paysage.name}" in dit and musique.name not in dit, dit
assert int(sonder(video)["streams"][0]["nb_read_frames"]) == 90
assert not list(sortie.glob("*temporaire*"))

# Un fondu enchaîné : rouge et bleu mélangés au milieu, un film plus court, la même force de son partout.
rouge, bleu, projet, video = (sortie / n for n in ("rouge.mp4", "bleu.mp4", "enchaîné.json", "enchaîné.mp4"))
for f, couleur, hz in ((rouge, "red", 440), (bleu, "blue", 660)):
    ffmpeg("-f", "lavfi", "-i", f"color={couleur}:s=960x540:r=30:d=3", "-f", "lavfi", "-i", f"sine=f={hz}:d=3", *h264, "-c:a", "aac", f)
cli("nouveau", projet)
cli("importer", projet, rouge, bleu)
cli("faire", projet, json.dumps({"action": "enchainer", "id": lire()["clips"][1]["id"], "duree": 30}))


def couleur(*source):
    r = subprocess.run([programmes / "outils" / f"ffmpeg{exe}", "-v", "error", *map(str, source), "-frames:v", "1", "-vf", "scale=1:1:flags=area", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"], capture_output=True)
    assert len(r.stdout) == 3, r.stderr
    return list(r.stdout)


def force(f, debut, duree):
    r = subprocess.run([programmes / "outils" / f"ffmpeg{exe}", "-v", "error", "-ss", str(debut), "-t", str(duree), "-i", str(f), "-ac", "1", "-f", "f32le", "-"], capture_output=True)
    v = array.array("f", r.stdout)
    return (sum(x * x for x in v) / len(v)) ** 0.5


cli("exporter", projet, video)
assert int(sonder(video)["streams"][0]["nb_read_frames"]) == 150
vues = cli("voir", projet, sortie / "enchaîné", 30, 75, 120).splitlines()
for n, vue, attendu in zip((30, 75, 120), vues, ((1, 0), (0.5, 0.5), (0, 1))):
    a, b = couleur("-i", vue), couleur("-ss", n / 30, "-i", video)
    print("fondu enchaîné", n, a, b)
    assert max(abs(x - y) for x, y in zip(a, b)) < 14, "l'aperçu et l'export se ressemblent"
    assert abs(a[0] / 255 - attendu[0]) < 0.08 and abs(a[2] / 255 - attendu[1]) < 0.08, a
forces = [force(video, t, 0.4) for t in (1, 2.3, 3.6)]
print("force du son avant, pendant, après :", forces)
assert max(forces) < min(forces) * 1.15, forces

# La vitesse : le film raccourcit ou s'allonge, les bonnes images, et un son qui garde sa hauteur.
def hauteur(f, debut=0.3, duree=0.6):
    r = subprocess.run([programmes / "outils" / f"ffmpeg{exe}", "-v", "error", "-ss", str(debut), "-t", str(duree), "-i", str(f), "-ac", "1", "-ar", "48000", "-f", "f32le", "-"], capture_output=True)
    v = array.array("f", r.stdout)
    return sum(a < 0 <= b for a, b in zip(v, v[1:])) / (len(v) / 48000)


# Du noir au blanc en trois secondes : la clarté dit quelle image du fichier on voit.
degrade = sortie / "dégradé.mp4"
ffmpeg("-f", "lavfi", "-i", "color=black:s=320x180:r=30:d=3,geq=lum='16+219*N/89':cb=128:cr=128", "-f", "lavfi", "-i", "sine=f=440:d=3", *h264, "-c:a", "aac", degrade)
rapide = sortie / "rapide.json"
for v in (0.25, 0.5, 1.5, 2, 4):
    rapide.unlink(missing_ok=True); cli("nouveau", rapide); cli("importer", rapide, degrade)
    cli("faire", rapide, json.dumps({"action": "vitesse", "id": json.loads(cli("lire", rapide))["clips"][0]["id"], "vitesse": v}))
    images = json.loads(cli("lire", rapide))["clips"][0]["duree"]
    assert images == -(-90 // v), (images, v)
    f = sortie / "rapide.mp4"
    cli("exporter", rapide, f)
    assert int(sonder(f)["streams"][0]["nb_read_frames"]) == images
    n = images // 2
    vue = cli("voir", rapide, sortie / "rapide", n)
    vus = [couleur("-i", vue)[1] / 255 * 89, couleur("-ss", n / 30, "-i", f)[1] / 255 * 89]
    hz = hauteur(f, 0.15, 0.4)
    print(f"vitesse {v} : {images} images, image {n * v:.0f} du fichier attendue, vue {vus[0]:.1f} et {vus[1]:.1f}, son à {hz:.0f} Hz, force {force(f, 0.15, 0.4):.3f}")
    assert all(abs(x - n * v) <= 3 + v for x in vus), (vus, n * v)
    assert abs(hz - 440) < 15, hz

# Le cadrage : moitié rouge, moitié bleue ; agrandie deux fois, on choisit le côté. Puis un zoom lent.
moities, cadre = sortie / "moitiés.png", sortie / "cadré.json"
ffmpeg("-f", "lavfi", "-i", "color=red:s=800x900:d=1", "-f", "lavfi", "-i", "color=blue:s=800x900:d=1", "-filter_complex", "hstack", "-frames:v", "1", moities)
cli("nouveau", cadre); cli("importer", cadre, moities)
photo_id = json.loads(cli("lire", cadre))["clips"][0]["id"]
for zoom, x, attendu in ((2, 0, (255, 0)), (2, 1, (0, 255)), (2, 0.5, (127, 127))):
    cli("faire", cadre, json.dumps({"action": "regler_clip", "id": photo_id, "zoom": zoom, "lumiere": 1}), json.dumps({"action": "cadrer_clip", "id": photo_id, "x": x, "y": 0.5}))
    c = couleur("-i", cli("voir", cadre, sortie / "cadré", 5))
    print("cadrage", zoom, x, c)
    assert abs(c[0] - attendu[0]) < 8 and abs(c[2] - attendu[1]) < 8, c
print("redessiner sans zoom lent :", cli("mesurer", cadre, 40).splitlines()[0])
cli("faire", cadre, json.dumps({"action": "regler_clip", "id": photo_id, "zoom": 0.5, "lumiere": 1}), json.dumps({"action": "zoomer_lentement", "id": photo_id, "debut": 1, "fin": 1.5}))
parts = [sum(couleur("-i", cli("voir", cadre, sortie / "cadré", n))) for n in (0, 45, 89)]
print("zoom lent, surface de la photo :", parts, "; redessiner :", cli("mesurer", cadre, 40).splitlines()[0])
assert parts[0] < parts[1] < parts[2] and abs(parts[2] / parts[0] - 2.25) < 0.2, parts
debut = time.time(); cli("exporter", cadre, sortie / "cadré.mp4"); lent = time.time() - debut
cli("faire", cadre, json.dumps({"action": "zoomer_lentement", "id": photo_id, "debut": 1, "fin": 1}))
debut = time.time(); cli("exporter", cadre, sortie / "cadré.mp4")
print(f"exporter 3 s de photo : {lent:.1f} s avec zoom lent, {time.time() - debut:.1f} s sans")
print("se déplacer dans le fondu :", cli("mesurer", projet, 60))
print("export vérifié")
