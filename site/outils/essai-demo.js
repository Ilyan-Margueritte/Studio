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
