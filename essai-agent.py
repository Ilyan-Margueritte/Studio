#!/usr/bin/env python3
"""Suit le mode d'emploi de l'agent à la lettre : chaque commande écrite dedans doit marcher.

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
texte = (studio / "agent/monter-un-film/SKILL.md").read_text(encoding="utf-8")
commandes = [l for bloc in re.findall(r"```\n(.*?)```", texte, re.S) for l in bloc.splitlines()]
assert len(commandes) > 10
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
for a in re.findall(r'`(\{"action":"(?:rogner|deplacer_clip|volume)".*?\})`', texte):
    cli("faire", "Film 1", json.dumps({**json.loads(a), "id": clip}))
f = film()
f["calques"][0]["couleur"] = [249, 200, 14]
cli("faire", "Film 1", json.dumps({"action": "modifier_calque", "calque": f["calques"][0]}))
f = film()
assert len(f["clips"]) == 1 and f["clips"][0]["duree"] == 90 and len(f["titres"]) >= 2, f
assert f["calques"][0]["couleur"] == [249, 200, 14] and (ici / "resultat.mp4").stat().st_size > 10_000
cli("voir", "Film 1", "images", "45")
print("mode d'emploi de l'agent : tout marche")
