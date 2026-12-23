#!/usr/bin/env python3
"""Contrôle le site avant publication : liens internes, fichiers, structure HTML. Sort en erreur au premier défaut.

    python3 site/outils/controle.py
"""
import re
import sys
import xml.etree.ElementTree as ET
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

SITE = Path(__file__).resolve().parent.parent
ADRESSE = "https://ilyan-margueritte.github.io/Studio/"
VIDES = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}


class Page(HTMLParser):
    def __init__(self, nom: str):
        super().__init__()
        self.nom, self.pile, self.ids, self.liens, self.defauts = nom, [], [], [], []
        self.balises: list[tuple[str, dict]] = []
        self.niveau = 0

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        self.balises.append((tag, a))
        if tag not in VIDES:
            self.pile.append(tag)
        if "id" in a:
            self.ids.append(a["id"])
        self.liens += [a[k] for k in ("href", "src") if k in a and tag != "base"]
        self.liens += [m.split()[0] for m in a.get("srcset", "").split(",") if m.strip()]
        if tag == "img" and not (a.get("alt") is not None and a.get("width") and a.get("height")):
            self.defauts.append(f"image sans alt, width ou height : {a.get('src')}")
        if tag in ("script", "link", "img", "source") and re.match(r"(https?:)?//", a.get("src") or (a.get("href", "") if a.get("rel") != "canonical" else "")):
            self.defauts.append(f"fichier chargé depuis un autre site : {a}")
        if m := re.fullmatch(r"h([1-6])", tag):
            n = int(m[1])
            if n > self.niveau + 1:
                self.defauts.append(f"titre h{n} après h{self.niveau}")
            self.niveau = n

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag not in VIDES:
            self.pile.pop()

    def handle_endtag(self, tag):
        if not self.pile or self.pile.pop() != tag:
            self.defauts.append(f"balise </{tag}> mal placée, ligne {self.getpos()[0]}")


def main() -> None:
    pages, defauts = {}, []
    for f in sorted(SITE.glob("*.html")):
        p = pages[f.name] = Page(f.name)
        p.feed(f.read_text("utf-8"))
        p.close()
        texte = f.read_text("utf-8")
        if p.pile:
            p.defauts.append(f"balises jamais fermées : {p.pile}")
        if len(p.ids) != len(set(p.ids)):
            p.defauts.append("identifiant en double")
        if sum(t == "h1" for t, _ in p.balises) != 1:
            p.defauts.append("il faut un seul h1")
        if "<title>" not in texte or 'name="description"' not in texte or '<html lang="fr">' not in texte:
            p.defauts.append("titre, description ou langue absents")
        if re.search(r"[\w.+-]+@[\w-]+\.\w+|/home/|C:\\Users", texte):
            p.defauts.append("adresse mail ou chemin personnel")
    svg = {f.name: set(re.findall(r'id="([^"]+)"', f.read_text("utf-8"))) for f in (SITE / "images").glob("*.svg")}
    for p in pages.values():
        for lien in p.liens:
            u = urlsplit(lien)
            if u.scheme or u.netloc:
                continue
            chemin = unquote(u.path)
            if chemin.startswith("/"):
                if p.nom != "404.html" or not chemin.startswith("/Studio/"):
                    p.defauts.append(f"lien absolu : {lien}")
                chemin = chemin.removeprefix("/Studio/")
            cible = SITE / (chemin or p.nom)
            if cible == SITE or chemin == "./":
                cible = SITE / "index.html"
            if not cible.is_file():
                p.defauts.append(f"fichier absent : {lien}")
            elif u.fragment:
                ids = pages[cible.name].ids if cible.suffix == ".html" else svg.get(cible.name, set())
                if u.fragment not in ids:
                    p.defauts.append(f"ancre absente : {lien}")
        defauts += [f"{p.nom} : {d}" for d in p.defauts]
    for ressource in re.findall(r"url\(([^)]+)\)", (SITE / "style.css").read_text("utf-8")):
        if not (SITE / ressource).is_file():
            defauts.append(f"style.css : fichier absent : {ressource}")
    for loc in ET.parse(SITE / "sitemap.xml").iter("{http://www.sitemaps.org/schemas/sitemap/0.9}loc"):
        if not loc.text.startswith(ADRESSE) or not (SITE / (loc.text.removeprefix(ADRESSE) or "index.html")).is_file():
            defauts.append(f"sitemap.xml : {loc.text}")
    # Le pied est recopié dans chaque page : une page oubliée se voit ici.
    if len({re.search(r"<footer.*</footer>", (SITE / n).read_text("utf-8"), re.S)[0] for n in pages}) != 1:
        defauts.append("le pied n'est pas le même dans toutes les pages")
    if defauts:
        sys.exit("\n".join(defauts))
    print(f"{len(pages)} pages contrôlées, aucun défaut")


if __name__ == "__main__":
    main()
