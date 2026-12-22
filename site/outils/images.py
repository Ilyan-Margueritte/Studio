#!/usr/bin/env python3
"""Refait toutes les images du site à partir d'un dossier de captures de Studio.

    pip install pillow
    python3 site/outils/images.py DOSSIER_DES_CAPTURES

Les captures sont celles du job « linux » de GitHub Actions (artefact « captures »), en 2732 x 1536.
Si l'interface a changé, ouvrir ensuite planche.png (dans le dossier courant) : elle montre chaque
découpe. Une découpe mal placée se corrige dans IMAGES, puis on relance.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SITE = Path(__file__).resolve().parent.parent
TOUT = (0, 0, 2732, 1536)
TELEPHONE = (0, 100, 1560, 1536)

# nom de l'image : (capture, découpe, largeur)
IMAGES = {
    # Écrans entiers, en grand et en moyen, puis la partie lisible sur un téléphone.
    "montage": ("montage", TOUT, 2000),
    "montage-1000": ("montage", TOUT, 1000),
    "montage-tel": ("montage", TELEPHONE, 900),
    "montage-clair": ("clair", TOUT, 2000),
    "montage-clair-1000": ("clair", TOUT, 1000),
    "montage-clair-tel": ("clair", TELEPHONE, 900),
    # Fenêtres seules.
    "sous-titres": ("parole", (846, 516, 1886, 1020), 1040),
    "exporter": ("exporter", (846, 498, 1886, 1038), 1040),
    # Mode d'emploi.
    "guide-accueil": ("accueil", (0, 0, 1500, 844), 1200),
    "guide-importer": ("montage", (0, 0, 1500, 844), 1200),
    "guide-couper": ("montage", (0, 880, 1560, 1536), 1200),
    "guide-titre": ("titre", (1232, 0, 2732, 844), 1200),
    "guide-motion": ("motion", (0, 0, 1626, 915), 1200),
    "guide-losange": ("motion-texte", (0, 920, 1720, 1536), 1200),
    "guide-scene": ("scene", (0, 980, 1560, 1536), 1200),
}


def partage(captures: Path) -> None:
    """L'image montrée quand on partage l'adresse du site (1200 x 630)."""
    im = Image.new("RGB", (1200, 630), "#0d0e11")
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 519, 630), fill="#f9c80e")
    icone = Image.open(SITE.parent / "crates/app/icone/studio.png").convert("RGB")
    im.paste(icone.crop((250, 180, 810, 845)).resize((118, 140), Image.LANCZOS), (54, 54))
    police = SITE.parent / "crates/rendu/polices/Jost.ttf"

    def texte(y: int, lignes: str, taille: int, graisse: int) -> None:
        f = ImageFont.truetype(str(police), taille)
        f.set_variation_by_axes([graisse])
        d.multiline_text((56, y), lignes, font=f, fill="#17181c", spacing=2)

    texte(226, "Studio", 104, 800)
    texte(374, "L'éditeur vidéo en français,\npensé pour les petits PC", 32, 600)
    texte(530, "Gratuit. Windows et Linux.", 26, 500)
    ecran = Image.open(captures / "montage.png").convert("RGB")
    ecran = ecran.crop((788, 0, 2212, 1536)).resize((676, 729), Image.LANCZOS)
    im.paste(ecran.crop((0, 0, 676, 630)), (524, 0))
    im.save(SITE / "images/partage.png", optimize=True)


def icones() -> None:
    im = Image.open(SITE.parent / "crates/app/icone/studio.png").convert("RGB")
    im.resize((180, 180), Image.LANCZOS).save(SITE / "images/icone-180.png", optimize=True)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    captures = Path(sys.argv[1])
    manquent = sorted({c for c, _, _ in IMAGES.values() if not (captures / f"{c}.png").is_file()})
    if manquent:
        sys.exit("Captures absentes : " + ", ".join(manquent))
    planche = Image.new("RGB", (4 * 400, -(-len(IMAGES) // 4) * 330), "#555")
    for i, (nom, (capture, boite, large)) in enumerate(IMAGES.items()):
        im = Image.open(captures / f"{capture}.png").convert("RGB")
        if boite[2] > im.width or boite[3] > im.height:
            sys.exit(f"{capture}.png fait {im.width} x {im.height} : la découpe de {nom} dépasse")
        im = im.crop(boite)
        im = im.resize((large, round(im.height * large / im.width)), Image.LANCZOS)
        im.save(SITE / f"images/{nom}.webp", quality=82, method=6)
        print(f"{nom}.webp  {im.width} x {im.height}  {(SITE / f'images/{nom}.webp').stat().st_size // 1024} Ko")
        im.thumbnail((390, 300))
        x, y = i % 4 * 400 + 5, i // 4 * 330 + 5
        planche.paste(im, (x, y))
        ImageDraw.Draw(planche).text((x, y + 305), nom, fill="white")
    planche.save("planche.png")
    partage(captures)
    icones()


if __name__ == "__main__":
    main()
