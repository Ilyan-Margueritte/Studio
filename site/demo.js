// Le petit film de l'accueil et les effets de Motion. Les mouvements viennent de crates/anim.
"use strict";

const borne = (x, a, b) => Math.min(b, Math.max(a, x));
const sortie = (p) => 1 - (1 - borne(p, 0, 1)) ** 4;
const doux = (p) => { p = borne(p, 0, 1); return p < .5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2; };
const depasse = (p) => { p = borne(p, 0, 1) - 1; return 1 + 2.7 * p ** 3 + 1.7 * p ** 2; };
const elastique = (p) => 1 - Math.exp(-7 * p) * Math.cos(p * 2.5 * Math.PI);
function chute(p) {
  const n = 7.5625, d = 2.75;
  if (p * d < 1) return n * p * p;
  if (p * d < 2) return n * (p - 1.5 / d) ** 2 + .75;
  if (p * d < 2.5) return n * (p - 2.25 / d) ** 2 + .9375;
  return n * (p - 2.625 / d) ** 2 + .984375;
}

// Montage : une suite de morceaux de vidéo, sans trou entre eux.
const FILM = [
  { source: "plage", nom: "Plage", depuis: 0, duree: 6 },
  { source: "marche", nom: "Marché", depuis: 0, duree: 4 },
  { source: "photo", nom: "Photo", depuis: 0, duree: 3 },
];
const longueur = (clips) => clips.reduce((s, c) => s + c.duree, 0);
/** Le morceau sous la tête, et le temps écoulé depuis son début. */
function sous(clips, t) {
  for (let i = 0; i < clips.length; i++) {
    if (t < clips[i].duree) return { i, dans: t };
    t -= clips[i].duree;
  }
  return null;
}
/** Coupe à `t`. Rend `null` si c'est trop près d'un bord. */
function couper(clips, t) {
  const s = sous(clips, t);
  if (!s || s.dans < .1 || clips[s.i].duree - s.dans < .1) return null;
  const c = clips[s.i];
  return clips.toSpliced(s.i, 1, { ...c, duree: s.dans }, { ...c, depuis: c.depuis + s.dans, duree: c.duree - s.dans });
}

if (typeof document === "undefined") {
  module.exports = { FILM, longueur, sous, couper };
} else {
  const calme = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (id) => document.getElementById(id);

  const LARGE = 14; // secondes montrées par la timeline
  const [tete, tetePuce, curseur, compteur, voie] = [$("tete"), $("tete-temps"), $("curseur"), $("compteur"), $("voie-video")];
  const [lire, coupe, supprime, annule] = [$("lire"), $("couper"), $("supprimer"), $("annuler")];
  let clips = FILM, choisi = 0, avant = [], t = 2, joue = false, dernier = 0;

  const temps = (s) => { const n = Math.floor(s * 30 + 1e-6); return `00:${String(Math.floor(n / 30)).padStart(2, "0")}:${String(n % 30).padStart(2, "0")}`; };

  function lettres(p) {
    const mot = p.textContent;
    p.setAttribute("aria-hidden", "true");
    p.replaceChildren(...[...mot].map((l) => Object.assign(document.createElement("span"), { textContent: l })));
    return [...p.children];
  }
  const titres = [["titre-1", .5, 3.3], ["titre-2", 6.4, 9.4], ["titre-3", 10.4, 99]].map(([id, d, f]) => ({ p: $(id), l: lettres($(id)), d, f }));
  const jour = lettres($("jour"));

  function titre({ p, l, d, f }) {
    p.hidden = t < d || t >= f;
    if (p.hidden) return;
    p.style.opacity = doux((f - t) / .3);
    l.forEach((e, i) => {
      const x = (t - d - i * Math.min(.6 / l.length, .05)) / .55;
      e.style.transform = `translateY(${(1 - (x > 0 ? elastique(x) : 0)) * .8}em)`;
      e.style.opacity = borne(x / .2, 0, 1);
    });
  }

  function image() {
    const s = sous(clips, t) ?? (clips.length ? { i: clips.length - 1, dans: clips.at(-1).duree } : null);
    const clip = s && clips[s.i], local = s ? clip.depuis + s.dans : 0;
    for (const n of ["plage", "marche", "photo"]) $(n).toggleAttribute("hidden", clip?.source !== n);
    if (clip) {
      $(`${clip.source}-soleil`).setAttribute("transform", `translate(${clip.source === "photo" ? 0 : local * 9} ${clip.source === "photo" ? 0 : -local * 3})`);
      $(`${clip.source}-sol`).setAttribute("transform", `translate(${clip.source === "photo" ? 0 : -(local * 16) % 160} 0)`);
    }
    $("rien").hidden = !!clip;
    // Scène Motion : fond, rond qui rebondit, carré qui tourne, lettres une à une.
    const m = t - 3.6, dedans = m >= 0 && m < 2.4;
    $("motion").toggleAttribute("hidden", !dedans);
    $("jour").hidden = !dedans;
    if (dedans) {
      const part = sortie((2.4 - m) / .4);
      $("motion").setAttribute("transform", `translate(${(1 - sortie(m / .5)) * 320 - (1 - part) * 320} 0)`);
      $("motion-rond").setAttribute("transform", `translate(160 68) scale(${Math.max(0, m > .3 ? elastique((m - .3) / .8) : 0)})`);
      const c = sortie((m - .6) / .7);
      $("motion-carre").setAttribute("transform", `translate(160 68) rotate(${(c - 1) * 180}) scale(${c})`);
      $("jour").style.transform = `translateX(${(part - 1) * 100}%)`;
      jour.forEach((e, i) => {
        const x = (m - .8 - i * .06) / .4;
        e.style.opacity = borne(x / .3, 0, 1);
        e.style.transform = `translateY(${(1 - depasse(x)) * .8}em)`;
      });
    }
    titres.forEach(titre);
    const x = `${t / LARGE * 100}%`;
    tete.style.left = x;
    tete.classList.toggle("fin", t > LARGE * .85);
    tetePuce.textContent = temps(t).slice(0, 5);
    compteur.textContent = temps(t);
    if (document.activeElement !== curseur || joue) curseur.value = t;
    curseur.setAttribute("aria-valuetext", `${t.toFixed(1).replace(".", ",")} secondes`);
    if (!joue) coupe.disabled = !couper(clips, t);
  }

  function rangee() {
    choisi = borne(choisi, 0, Math.max(0, clips.length - 1));
    voie.replaceChildren(...clips.map((c, i) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = `clip ${c.source}`;
      b.style.width = `${c.duree / LARGE * 100}%`;
      b.style.backgroundPositionX = `${-c.depuis * 40}px`;
      b.setAttribute("aria-pressed", i === choisi);
      b.append(Object.assign(document.createElement("span"), { textContent: c.nom }));
      b.onclick = () => { choisi = i; [...voie.children].forEach((e, j) => e.setAttribute("aria-pressed", j === i)); };
      return b;
    }));
    supprime.disabled = !clips.length;
    annule.disabled = !avant.length;
    lire.disabled = !clips.length;
    t = Math.min(t, longueur(clips));
    image();
  }
  function changer(neufs) {
    avant.push({ clips, choisi });
    clips = neufs;
  }

  function battre(maintenant) {
    if (!joue) return;
    t += Math.min(.1, (maintenant - dernier) / 1000);
    dernier = maintenant;
    if (t >= longueur(clips)) { t = longueur(clips); jouer(false); return; }
    image();
    requestAnimationFrame(battre);
  }
  function jouer(oui) {
    joue = oui && clips.length > 0;
    lire.querySelector("use").setAttribute("href", `images/icones.svg#${joue ? "pause" : "play"}`);
    lire.querySelector("span").textContent = joue ? "Pause" : "Lire";
    coupe.disabled = joue ? false : !couper(clips, t);
    if (joue) {
      if (t >= longueur(clips) - .05) t = 0;
      dernier = performance.now();
      requestAnimationFrame(battre);
    } else image();
  }

  lire.onclick = () => jouer(!joue);
  curseur.oninput = () => { t = Math.min(+curseur.value, longueur(clips)); jouer(false); };
  coupe.onclick = () => {
    const neufs = couper(clips, t);
    if (!neufs) return;
    const { i } = sous(clips, t);
    jouer(false);
    changer(neufs);
    choisi = i + 1;
    rangee();
    voie.children[choisi].focus(); // « Couper ici » vient d'être désactivé : le clavier continue ici.
  };
  supprime.onclick = () => { jouer(false); changer(clips.toSpliced(choisi, 1)); rangee(); if (!clips.length) annule.focus(); };
  annule.onclick = () => { const a = avant.pop(); if (a) { jouer(false); ({ clips, choisi } = a); rangee(); if (!avant.length) lire.focus(); } };

  rangee();
  // Une seule lecture sans clic, quand le film apparaît, si l'ordinateur ne demande pas moins de
  // mouvement et si personne n'y a touché. Hors de vue, la lecture s'arrête.
  let neuf = !calme;
  $("scene").closest(".essayer").addEventListener("click", () => (neuf = false));
  curseur.addEventListener("input", () => (neuf = false));
  new IntersectionObserver((vues) => {
    const visible = vues.at(-1).intersectionRatio >= .5;
    if (!visible) { if (joue) jouer(false); return; }
    if (neuf) { neuf = false; t = 0; jouer(true); }
  }, { threshold: .5 }).observe($("scene"));

  // Effets de la page Motion.
  const essai = $("essai"), morceaux = lettres(essai);
  const EFFETS = {
    fondu: (p) => ({ o: doux(p) }),
    gauche: (p) => ({ x: (sortie(p) - 1) * 100 }),
    bas: (p) => ({ y: (1 - sortie(p)) * 100 }),
    rebondit: (p) => ({ e: Math.max(0, elastique(p)) }),
    zoom: (p) => ({ e: 1 + (1 - sortie(p)) * 1.5, o: p / .35 }),
    tourne: (p) => ({ r: (sortie(p) - 1) * 180, e: sortie(p), o: p / .35 }),
    tombe: (p) => ({ y: (chute(p) - 1) * 100 }),
    balance: (p) => ({ r: 35 * (1 - p) * Math.exp(-2 * p) * Math.cos(p * 3 * Math.PI), o: p / .35 }),
    flotte: (p, s) => ({ y: 1.8 * 2 * Math.sin(s / 2.6 * 2 * Math.PI) }),
    bat: (p, s) => ({ e: 1 + .06 * Math.sin(s * 2 * Math.PI) }),
    berce: (p, s) => ({ r: 6 * Math.sin(s / 2.2 * 2 * Math.PI) }),
    lent: (p) => ({ e: 1 + .2 * p }),
    tremble: (p, s) => ({ x: .4 * Math.sin(s / .11 * 2 * Math.PI), y: .6 * Math.sin(s / .083 * 2 * Math.PI), r: 1.2 * Math.sin(s / .17 * 2 * Math.PI) }),
  };
  const DUREE = { fondu: .6, gauche: .7, bas: .7, rebondit: 1, zoom: .7, tourne: .8, tombe: 1.1, balance: 1.2, lettres: 1, machine: 1.1, flotte: 5.2, bat: 3, berce: 4.4, lent: 3, tremble: 1.2 };
  let tour = 0;
  function poser() {
    essai.style.transform = essai.style.opacity = "";
    morceaux.forEach((e) => (e.style.transform = e.style.opacity = ""));
  }
  function animer(nom) {
    const moi = ++tour, debut = performance.now();
    poser();
    (function pas(maintenant) {
      if (moi !== tour) return;
      const s = Math.max(0, maintenant - debut) / 1000, p = s / DUREE[nom];
      if (p >= 1) return poser();
      if (nom === "lettres" || nom === "machine") {
        morceaux.forEach((e, i) => {
          const part = i / morceaux.length, l = (p - part * .5) / .5;
          if (nom === "machine") { e.style.opacity = p > part ? 1 : 0; return; }
          e.style.opacity = borne(l / .3, 0, 1);
          e.style.transform = `translateY(${(1 - depasse(l)) * .8}em)`;
        });
      } else {
        const { x = 0, y = 0, e = 1, r = 0, o = 1 } = EFFETS[nom](p, s);
        essai.style.transform = `translate(${x}%, ${y}%) rotate(${r}deg) scale(${e})`;
        essai.style.opacity = borne(o, 0, 1);
      }
      requestAnimationFrame(pas);
    })(debut);
  }
  $("effets").onclick = (ev) => {
    const b = ev.target.closest("button");
    if (!b) return;
    for (const a of $("effets").querySelectorAll("button")) a.setAttribute("aria-pressed", a === b);
    animer(b.dataset.effet);
  };
}
