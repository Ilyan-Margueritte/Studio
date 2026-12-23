#!/usr/bin/env python3
"""Suit les modes d'emploi de l'agent à la lettre : chaque commande écrite dedans doit marcher.

Usage : python3 essai-agent.py DOSSIER_STUDIO VIDEO_QUI_PARLE   (STUDIO_DONNEES indique où ranger le film)
"""
import json, os, pathlib, re, shlex, shutil, subprocess, sys

studio, video = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
ici = pathlib.Path(os.environ["STUDIO_DONNEES"]).resolve().parent / "essai-agent"
ici.mkdir(exist_ok=True)
shutil.copy(video, ici / "video.mp4")


def cli(*a):
    r = subprocess.run([studio / "studio-cli", *a], cwd=ici, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, (a, r.stderr)
    return r.stdout


def film():
    return json.loads(cli("lire", "Film 1"))


cli("nouveau", "Film 1")
cli("importer", "Film 1", "video.mp4")


def lire(skill):
    texte = (studio / "agent" / skill / "SKILL.md").read_text(encoding="utf-8")
    commandes = [l for bloc in re.findall(r"```\n(.*?)```", texte, re.S) for l in bloc.splitlines()]
    assert len(commandes) > 8, skill
    return texte, commandes


texte, commandes = lire("monter-un-film")
cree = None
for ligne in commandes:
    mots = shlex.split(ligne)[1:]
    # Les numéros du mode d'emploi sont des exemples : on met celui qui vient d'être créé.
    if mots[0] == "faire" and "id" in (a := json.loads(mots[2])):
        mots[2] = json.dumps({**a, "id": cree})
    sortie = cli(*mots)
    print("ok", ligne)
    if mots[0] == "faire" and sortie.strip():
        cree = int(sortie)
    if mots[0] == "ecouter":
        assert "country" in sortie, sortie

# Les autres actions citées dans le texte.
clip = film()["clips"][0]["id"]
for a in re.findall(r'`(\{"action":"(?:rogner|deplacer_clip|volume|fondre|filtrer)".*?\})`', texte):
    cli("faire", "Film 1", json.dumps({**json.loads(a), "id": clip}))
element = json.loads(re.search(r'`(\{"action":"ajouter_element".*?\}\})`', texte)[1])
element = int(cli("faire", "Film 1", json.dumps(element)))
f = film()
assert f["clips"][0]["filtre"]["style"] == "chaud" and f["scenes"][-1]["id"] == element and f["scenes"][-1]["element"], f
cli("faire", "Film 1", json.dumps({"action": "supprimer", "id": element}))
f = film()
f["calques"][0]["couleur"] = [249, 200, 14]
cli("faire", "Film 1", json.dumps({"action": "modifier_calque", "calque": f["calques"][0]}))
cli("faire", "Film 1", json.dumps({"action": "coller", "image": 60, "morceaux": {"debut": f["titres"][0]["debut"], "titres": [f["titres"][0]]}}))
assert film()["titres"][-1]["debut"] == 60
f = film()
assert len(f["clips"]) == 1 and f["clips"][0]["duree"] == 90 and len(f["titres"]) >= 2, f
assert f["calques"][0]["couleur"] == [249, 200, 14] and (ici / "resultat.mp4").stat().st_size > 10_000
cli("voir", "Film 1", "images", "45")
# Un fichier qui ne sert plus se retire.
clip = int(cli("importer", "Film 1", "video.mp4").split()[-1])
cli("faire", "Film 1", json.dumps({"action": "supprimer", "id": clip}))
retirer = json.loads(re.search(r'`(\{"action":"retirer_media".*?\})`', texte)[1])
cli("faire", "Film 1", json.dumps({**retirer, "id": film()["medias"][-1]["id"]}))
f = film()
assert sum(m["genre"] == "video" for m in f["medias"]) == 1
# Posés à 30 et 60, les sons ont suivi leur image quand `rogner` a enlevé la première seconde du clip.
assert sorted(m["debut"] for m in f["musiques"] if m["piste"] == "sons") == [0, 30], f["musiques"]

# Film neuf : les numéros de l'exemple sont les vrais.
for ligne in lire("animer-un-film")[1]:
    cli(*shlex.split(ligne)[1:])
    print("ok", ligne[:90])
annonce = json.loads(cli("lire", "Annonce"))
assert [c["texte"] for c in annonce["calques"] if c["texte"]] == ["Nouveau", "Tout en un clic", "Disponible demain"]
assert annonce["scenes"][0]["nom"] == "Accroche" and [c["nom"] for c in annonce["calques"] if c["nom"]] == ["Mot fort"]
assert len(list((ici / "images-annonce").glob("*.png"))) == 5 and (ici / "annonce.mp4").stat().st_size > 10_000

# Une scène de Médias, posée deux fois, puis l'une détachée et l'autre rangée.
citees = {json.loads(a)["action"]: json.loads(a) for a in re.findall(r'`(\{"action":"(?:creer|poser|detacher|ranger)_scene".*?\})`', lire("animer-un-film")[0])}
scene = int(cli("faire", "Annonce", json.dumps(citees["creer_scene"])))
annonce = lambda: json.loads(cli("lire", "Annonce"))
avant = len(annonce()["scenes"])
poser = lambda debut: int(cli("faire", "Annonce", json.dumps({**citees["poser_scene"], "id": scene, "debut": debut})))
assert poser(300) == scene
copie = poser(600)
assert copie != scene and len(annonce()["scenes"]) == avant + 1
for action in ["detacher_scene", "ranger_scene"]:
    cli("faire", "Annonce", json.dumps({**citees[action], "id": copie}))
assert [s["rangee"] for s in annonce()["scenes"]][-2:] == [False, True]
cli("faire", "Annonce", json.dumps({"action": "supprimer", "id": copie}), json.dumps({"action": "supprimer", "id": scene}))

# Chaque effet et chaque forme cités existent vraiment.
texte = lire("animer-un-film")[0]
def noms(ligne):
    return re.findall(r"`([a-z_]+)`", ligne)
formes = noms(next(l for l in texte.splitlines() if "contient des **calques**" in l).split("**calques**")[1])
assert len(formes) == 16, formes
formes += noms(next(l for l in texte.splitlines() if l.startswith("Neuf autocollants")).split("`couleur`")[0])
assert len(formes) == 25, formes
for f in formes:
    if f != "image":
        cli("faire", "Annonce", json.dumps({"action": "ajouter_calque", "debut": 0, "forme": f, "scene": 1}))
essais = 0
for ligne in texte.splitlines():
    if ligne.startswith("| `entree`") or ligne.startswith("| `continu`"):
        _, moments, effets, _ = ligne.split("|")
        for m in noms(moments):
            for e in noms(effets):
                cli("faire", "Annonce", json.dumps({"action": "animer_calque", "id": 4, "moment": m, "effet": e}))
                essais += 1
assert essais == 26 * 2 + 12, essais
# Le modèle de plugin du mode d'emploi, et ceux livrés, passent la vérification.
texte = (studio / "agent" / "creer-un-plugin" / "SKILL.md").read_text(encoding="utf-8")
(ici / "mon-plugin.studioplugin").write_text(re.findall(r"```json\n(\{.*?)```", texte, re.S)[0], encoding="utf-8")
for ligne in re.search(r"```\n(studio-cli plugin.*?)```", texte, re.S)[1].splitlines():
    assert "Ce plugin est correct." in cli(*shlex.split(ligne)[1:])
    print("ok", ligne)
print("mode d'emploi de l'agent : tout marche")
