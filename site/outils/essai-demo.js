// Essai du montage de l'accueil : node site/outils/essai-demo.js
const assert = require("node:assert");
const { FILM, longueur, sous, couper } = require("../demo.js");

const deux = couper(FILM, 2);
assert.deepEqual(deux.map((c) => [c.source, c.depuis, c.duree]), [["plage", 0, 2], ["plage", 2, 4], ["marche", 0, 4], ["photo", 0, 3]]);
assert.equal(longueur(deux), longueur(FILM));
assert.deepEqual(sous(deux, 2), { i: 1, dans: 0 });
assert.deepEqual(sous(deux.toSpliced(0, 1), 5), { i: 1, dans: 1 }, "le trou se referme");
for (const bord of [0, .05, 6, 13, 99]) assert.equal(couper(FILM, bord), null);
assert.equal(couper([], 1), null);
console.log("démo : tout va bien");

// Le bouton « Télécharger » : le bon fichier selon le système.
const { systeme, choisir } = require("../site.js");
const lien = (name) => ({ name, browser_download_url: `https://github.com/Ilyan-Margueritte/Studio/releases/download/v1/${name}` });
const v = { assets: ["studio.deb", "Studio-Windows.zip", "Studio-Installer.exe"].map(lien) };
assert.strictEqual(systeme("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), "Windows");
assert.strictEqual(systeme("Mozilla/5.0 (X11; Linux x86_64)"), "Linux");
assert.strictEqual(systeme("Mozilla/5.0 (Linux; Android 14)"), null);
assert.strictEqual(systeme("Mozilla/5.0 (Macintosh; Intel Mac OS X)"), null);
assert.strictEqual(choisir(v, "Windows").name, "Studio-Installer.exe");
assert.strictEqual(choisir(v, "Linux").name, "studio.deb");
assert.strictEqual(choisir({ assets: [lien("Studio-Windows.zip")] }, "Windows").name, "Studio-Windows.zip");
assert.strictEqual(choisir({ assets: [{ name: "studio.deb", browser_download_url: "https://ailleurs.example/studio.deb" }] }, "Linux"), undefined);
assert.strictEqual(choisir(v, null), undefined);
console.log("téléchargement : le bon fichier");
