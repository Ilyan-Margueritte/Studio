#!/usr/bin/env python3
"""Met à jour la liste des dépendances de LICENCES.md, et refuse GPL et AGPL.

Usage : python3 licences.py [--verifier]
"""
import json, re, subprocess, sys

m = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1"]))
interne = set(m["workspace_members"])
paquets = sorted((p for p in m["packages"] if p["id"] not in interne), key=lambda p: (p["name"], p["version"]))


def interdit(licence):
    # Une licence au choix (« GPL OR MIT ») est acceptée si une des options est libre de GPL.
    options = re.split(r"\s+OR\s+|/", licence.replace("(", "").replace(")", ""))
    return all(re.search(r"\bA?GPL", o) for o in options)


refus = [f"{p['name']} {p['version']} : {p['license']}" for p in paquets if not p["license"] or interdit(p["license"])]
if refus:
    sys.exit("Licence interdite ou absente :\n" + "\n".join(refus))
liste = "".join(f"| {p['name']} | {p['version']} | {p['license']} |\n" for p in paquets)
repere = "<!-- liste produite par licences.py -->\n"
texte = open("LICENCES.md", encoding="utf-8").read()
neuf = texte.split(repere)[0] + repere + "\n| Bibliothèque | Version | Licence |\n|---|---|---|\n" + liste
if "--verifier" in sys.argv:
    if neuf != texte:
        sys.exit("LICENCES.md n'est pas à jour : lancez python3 licences.py")
else:
    open("LICENCES.md", "w", encoding="utf-8").write(neuf)
print(len(paquets), "bibliothèques, aucune sous GPL ou AGPL")
