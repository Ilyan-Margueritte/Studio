#!/usr/bin/env python3
"""Écrit plugins/catalogue.json, que Studio lit : déposer un fichier dans site/plugins suffit."""
import json
from pathlib import Path

dossier = Path(__file__).resolve().parent.parent / "plugins"
liste = []
for f in sorted(dossier.glob("*.studioplugin")):
    p = json.loads(f.read_text("utf-8"))
    if f.stem != p["id"]:
        raise SystemExit(f"{f.name} : le fichier doit porter l'identifiant « {p['id']} »")
    liste.append({k: p.get(k, "") for k in ("id", "nom", "description")})
(dossier / "catalogue.json").write_text(json.dumps(liste, ensure_ascii=False), "utf-8")
print(f"{len(liste)} plugins au catalogue")
