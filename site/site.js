// Lit la dernière version publiée sur GitHub et affiche les nouveautés de donnees.js.
// Sans ce fichier, ou si GitHub ne répond pas, chaque page garde un texte et des liens valables.
"use strict";
const DEPOT = "https://github.com/Ilyan-Margueritte/Studio";
const API = "https://api.github.com/repos/Ilyan-Margueritte/Studio/releases";

/** `null` : rien n'est publié. Une erreur : GitHub ne répond pas. */
async function lireGithub(adresse) {
  const r = await fetch(adresse, { headers: { Accept: "application/vnd.github+json" }, signal: AbortSignal.timeout(8000) });
  if (r.status === 404) return null;
  if (!r.ok) throw new Error(`GitHub : ${r.status}`);
  return r.json();
}
const fichier = (v, nom) => v.assets?.find((a) => nom.test(a.name) && a.browser_download_url.startsWith(`${DEPOT}/releases/download/`));
const mo = (o) => `${Math.round(o / 1e6)}\u00a0Mo`;
const jour = (d) => new Date(d).toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" });
const numero = (v) => v.tag_name.replace(/^v/, "");
const el = (nom, texte, enfants = []) => {
  const e = document.createElement(nom);
  e.textContent = texte;
  e.append(...enfants);
  return e;
};

/** « Windows », « Linux », ou `null` : Mac, téléphone, inconnu. Android se dit aussi « Linux ». */
function systeme(agent) {
  if (/Windows/.test(agent)) return "Windows";
  if (/Android|iPhone|iPad|Mac/.test(agent)) return null;
  return /Linux/.test(agent) ? "Linux" : null;
}
const FICHIERS = { Windows: ["Studio-Installer.exe", "Studio-Windows.zip"], Linux: ["studio.deb"] };
const nomme = (v, nom) => fichier(v, new RegExp(`^${nom.replaceAll(".", "\\.")}$`));
/** Le fichier à descendre sur ce système, ou rien. */
const choisir = (v, sys) => (FICHIERS[sys] ?? []).map((nom) => nomme(v, nom)).find(Boolean);

async function versions() {
  const boutons = document.querySelectorAll("[data-telecharger]");
  if (!boutons.length) return;
  const statut = document.querySelector("[data-statut]") ?? document.querySelector("[data-version]");
  let v;
  try {
    v = await lireGithub(`${API}/latest`);
  } catch {
    // Les liens gardent leur adresse de départ : la page Télécharger, puis les versions sur GitHub.
    if (statut) statut.textContent = "GitHub ne répond pas. Réessayez dans un moment.";
    return;
  }
  const sys = systeme(navigator.userAgent), f = v && choisir(v, sys);
  const grand = document.querySelector(".geant");
  if (f) {
    for (const b of boutons) b.href = f.browser_download_url;
    if (statut) statut.textContent = `Version ${numero(v)} pour ${sys}, ${mo(f.size)}.`;
  } else if (!v) {
    if (statut) statut.textContent = "La première version arrive bientôt.";
    // Sur la page Télécharger, le bouton mènerait à une liste vide : il attend.
    if (document.getElementById("paquets")) {
      grand.removeAttribute("href");
      grand.setAttribute("aria-disabled", "true");
      grand.querySelector("span").textContent = "Bientôt disponible";
    }
  } else if (statut) {
    statut.textContent = sys ? `Pas encore de fichier pour ${sys}.` : "Studio marche sur un PC Windows ou Linux.";
  }
  if (v) autres(v, f);
}

/** La page Télécharger : les autres fichiers, et les empreintes. */
function autres(v, principal) {
  const liste = document.querySelector("[data-autres]");
  if (!liste) return;
  const details = document.querySelector("[data-details]"), empreintes = [];
  for (const li of liste.children) {
    const f = nomme(v, li.dataset.fichier);
    if (!f) continue;
    li.firstElementChild.href = f.browser_download_url;
    li.hidden = liste.hidden = false;
    // GitHub calcule l'empreinte à l'envoi du fichier ; les versions anciennes n'en ont pas.
    if (f.digest?.startsWith("sha256:")) empreintes.push(el("dt", f.name), el("dd", "", [el("code", f.digest.slice(7))]));
  }
  if (empreintes.length) details.replaceChildren(...empreintes);
  // Sans fichier pour ce système, le gros bouton montre la liste.
  if (!principal && !liste.hidden) document.querySelector(".geant").href = "#paquets-liste";
}

async function journal() {
  const zone = document.getElementById("journal");
  if (!zone) return;
  try {
    const liste = (await lireGithub(`${API}?per_page=10`))?.filter((v) => !v.draft && !v.prerelease);
    if (!liste?.length) return;
    zone.replaceChildren(...liste.map((v) => {
      const notes = el("p", (v.body ?? "").replace(/\r/g, "").trim() || "Pas de note pour cette version.");
      notes.className = "notes";
      const lien = el("a", `Ouvrir la version ${numero(v)} sur GitHub`);
      lien.href = `${DEPOT}/releases/tag/${encodeURIComponent(v.tag_name)}`;
      return el("article", "", [el("h3", `Studio ${numero(v)}, ${jour(v.published_at)}`), notes, el("p", "", [lien])]);
    }));
  } catch {
    const lien = el("a", "Ouvrir la page des versions sur GitHub");
    lien.href = `${DEPOT}/releases`;
    zone.replaceChildren(el("p", "GitHub ne répond pas : la liste des versions ne peut pas s’afficher ici."), el("p", "", [lien]));
  }
}

function nouveautes() {
  if (typeof NOUVEAUTES === "undefined") return;
  for (const [cle, pret] of [["attente", false], ["pret", true]]) {
    const liste = NOUVEAUTES.filter((n) => n.pret === pret);
    for (const ul of document.querySelectorAll(`[data-nouveautes="${cle}"]`)) {
      ul.replaceChildren(...liste.map((n) => el("li", "", [el("strong", n.nom), n.texte])));
      ul.closest("section").hidden = !liste.length;
    }
  }
}

if (typeof document === "undefined") {
  module.exports = { systeme, choisir };
} else {
  nouveautes();
  versions();
  journal();
}
