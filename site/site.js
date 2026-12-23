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

function montrer(paquet, version, f, systeme) {
  paquet.querySelector("[data-statut]").textContent = `Studio ${numero(version)} pour ${systeme}, publié le ${jour(version.published_at)}.`;
  const b = paquet.querySelector("[data-bouton]");
  b.href = f.browser_download_url;
  b.textContent = `Télécharger pour ${systeme} (${mo(f.size)})`;
  const details = paquet.querySelector("[data-details]");
  details.append(el("dt", "Fichier"), el("dd", f.name));
  // GitHub calcule l'empreinte à l'envoi du fichier ; les versions anciennes n'en ont pas.
  if (f.digest?.startsWith("sha256:")) details.append(el("dt", "Empreinte SHA-256"), el("dd", "", [el("code", f.digest.slice(7))]));
  details.hidden = false;
}

async function versions() {
  const accueil = document.querySelector("[data-version]"), windows = document.getElementById("paquet-windows"), linux = document.getElementById("paquet-linux");
  if (!accueil && !windows) return;
  let v;
  try {
    v = await lireGithub(`${API}/latest`);
  } catch {
    for (const paquet of [windows, linux]) if (paquet) paquet.querySelector("[data-statut]").textContent = "GitHub ne répond pas : impossible de savoir d’ici si une version est publiée. La liste est sur la page des versions.";
    return;
  }
  const zip = v && fichier(v, /^Studio-Windows\.zip$/);
  if (accueil && zip) accueil.textContent = `Gratuit, sans compte. Version ${numero(v)} pour Windows, ${mo(zip.size)}.`;
  if (windows && zip) montrer(windows, v, zip, "Windows");
  const archive = v && fichier(v, /^Studio-Linux\.tar\.gz$/);
  if (linux && archive) montrer(linux, v, archive, "Linux");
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
  for (const e of document.querySelectorAll("[data-limite]")) {
    e.hidden = !!NOUVEAUTES.find((n) => n.id === e.dataset.limite)?.pret;
  }
}

nouveautes();
versions();
journal();
