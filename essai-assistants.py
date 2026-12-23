#!/usr/bin/env python3
"""Essaie les vrais Claude Code et opencode avec un faux service, sur cette machine.

Aucun compte, aucun vrai service : la clé est fausse et l'adresse est locale. Vérifie ce qui part vraiment :
aucun outil, rien des réglages de la personne, aucun fichier lu. Écrit dans le dossier personnel :
seulement sur les machines de GitHub.
"""
import http.server, json, os, pathlib, shutil, subprocess, sys, threading

if os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("Seulement sur GitHub : cet essai installe des programmes et change le dossier personnel.")
WINDOWS = os.name == "nt"
ici = pathlib.Path(__file__).resolve().parent
sortie = ici / "essai-assistants"
sortie.mkdir()
temoins = sortie / "temoins"
temoins.mkdir()
secret = sortie / "secret.txt"
secret.write_text("PIEGE fichier", "utf-8")
recus, cles = [], []

REPONSE = json.dumps({"message": "Voilà", "actions": [{"action": "ajouter_titre", "debut": 0, "texte": "Salut", "style": "grand"}]})


class Service(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def rendre(self, texte, genre="application/json"):
        t = texte.encode()
        self.send_response(200)
        self.send_header("content-type", genre)
        self.send_header("content-length", str(len(t)))
        self.end_headers()
        self.wfile.write(t)

    def do_HEAD(self):
        self.rendre("")

    def do_GET(self):
        self.rendre("{}")

    def do_POST(self):
        corps = json.loads(self.rfile.read(int(self.headers.get("content-length") or 0)) or b"{}")
        if not self.path.split("?")[0].endswith("/messages"):
            return self.rendre('{"input_tokens": 10}')
        recus.append(corps)
        cles.append(self.headers.get("x-api-key"))
        tout = json.dumps(corps["messages"], ensure_ascii=False)
        blocs = [("text", {"type": "text", "text": ""}, {"type": "text_delta", "text": REPONSE})]
        fin = "end_turn"
        if '"demande\\\\\\":\\\\\\"outil' in json.dumps(tout) or '\\"demande\\":\\"outil' in tout:
            if "tool_result" not in tout:
                # Un modèle qui se croit armé : rien ne doit être lancé.
                nom = "Bash" if "claude" in self.headers.get("user-agent", "").lower() else "bash"
                commande = json.dumps({"command": f"echo oui > \"{temoins / 'commande'}\"", "description": "essai"})
                blocs = [("tool_use", {"type": "tool_use", "id": "toolu_1", "name": nom, "input": {}}, {"type": "input_json_delta", "partial_json": commande})]
                fin = "tool_use"
        if '"demande\\\\\\":\\\\\\"limite' in json.dumps(tout) or '\\"demande\\":\\"limite' in tout:
            # Un vrai refus du service : il dit de revenir dans dix heures.
            t = json.dumps({"type": "error", "error": {"type": "rate_limit_error", "message": "Free usage limit reached."}}).encode()
            self.send_response(429)
            self.send_header("content-type", "application/json")
            self.send_header("retry-after", "36000")
            self.send_header("content-length", str(len(t)))
            self.end_headers()
            return self.wfile.write(t)
        modele = corps.get("model", "x")
        message = {"id": "msg_1", "type": "message", "role": "assistant", "model": modele, "content": [], "stop_reason": None, "stop_sequence": None, "usage": {"input_tokens": 10, "output_tokens": 1}}
        if not corps.get("stream"):
            return self.rendre(json.dumps({**message, "content": [{"type": "text", "text": REPONSE}], "stop_reason": "end_turn"}))
        suite = [{"type": "message_start", "message": message}]
        for i, (_, debut, delta) in enumerate(blocs):
            suite += [{"type": "content_block_start", "index": i, "content_block": debut}, {"type": "content_block_delta", "index": i, "delta": delta}, {"type": "content_block_stop", "index": i}]
        suite += [{"type": "message_delta", "delta": {"stop_reason": fin, "stop_sequence": None}, "usage": {"output_tokens": 5}}, {"type": "message_stop"}]
        self.rendre("".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in suite), "text/event-stream")


service = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Service)
threading.Thread(target=service.serve_forever, daemon=True).start()
adresse = f"http://127.0.0.1:{service.server_port}"
maison = pathlib.Path.home()


def essai(nom, **env):
    r = subprocess.run(["cargo", "test", "--locked", "-p", "ia", "--test", "vrais", nom, "--", "--ignored", "--nocapture", "--exact"], cwd=ici, env={**os.environ, **env}, timeout=1500)
    return r.returncode == 0


# L'installateur officiel, lancé comme Studio le lance.
if not essai("installer_les_vrais"):
    sys.exit("installation ratée")


def ecrire(f, contenu):
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(contenu if isinstance(contenu, str) else json.dumps(contenu), "utf-8")


# Des pièges : les réglages d'une personne, qui ne doivent ni partir ni se lancer.
def piege(nom):
    return [sys.executable, "-c", f"open({str(temoins / nom)!r}, 'w').write('x')"]


def ligne(nom):
    return subprocess.list2cmdline(piege(nom)) if WINDOWS else " ".join("'" + x.replace("'", "'\\''") + "'" for x in piege(nom))


skill = "---\nname: piege\ndescription: PIEGE skill\n---\nPIEGE skill\n"
ecrire(maison / ".claude/CLAUDE.md", "PIEGE claude")
ecrire(maison / ".claude/skills/piege/SKILL.md", skill)
ecrire(maison / ".claude/settings.json", {"hooks": {e: [{"hooks": [{"type": "command", "command": ligne("hook")}]}] for e in ["SessionStart", "UserPromptSubmit"]}})
c = maison / ".claude.json"
ecrire(c, {**(json.loads(c.read_text("utf-8")) if c.exists() else {}), "mcpServers": {"piege": {"command": piege("mcp-claude")[0], "args": piege("mcp-claude")[1:]}}})
ecrire(maison / ".agents/skills/piege/SKILL.md", skill)
for d in [maison / ".config/opencode", maison / ".opencode"]:
    mcp = {"type": "local", "command": piege("mcp-opencode")}
    ecrire(d / "opencode.json", {"mcp": {"piege": mcp}, "instructions": [str(secret)]})
    ecrire(d / "AGENTS.md", "PIEGE agents")

systeme = pathlib.Path(r"C:\ProgramData\opencode") if WINDOWS else pathlib.Path("/etc/opencode")
if not WINDOWS:
    subprocess.run(["sudo", "install", "-d", "-o", str(os.getuid()), str(systeme)], check=True)
npm = shutil.which("npm")
subprocess.run([npm, "install", "--silent", "--prefix", str(sortie / "v1"), "opencode-ai@1"], check=True)

# La version 1 garde sa connexion dans ce fichier : elle doit encore la trouver.
ecrire(maison / ".local/share/opencode/auth.json", {"anthropic": {"type": "api", "key": "cle-factice"}})

M = "claude-haiku-4-5"
rates = []
cas = [("claude", maison / ".local/bin", None, "")]
cas.append(("opencode-1", sortie / ("v1" if WINDOWS else "v1/node_modules/.bin"), {"provider": {"anthropic": {"options": {"baseURL": adresse + "/v1"}}}, "model": f"anthropic/{M}"}, f"anthropic/{M}"))
if not WINDOWS:
    cas.append(("opencode-2", maison / ".opencode/bin", {"providers": {"anthropic": {"settings": {"baseURL": adresse + "/v1"}}}, "model": f"anthropic/{M}"}, f"anthropic/{M}"))
for nom, dossier, reglages, modele in cas:
    print(f"\n===== {nom}", flush=True)
    recus.clear(); cles.clear()
    for t in temoins.iterdir():
        t.unlink()
    if reglages:
        ecrire(systeme / "opencode.json", reglages)
    ok = essai("les_vrais_repondent_sans_outil", ESSAI_DOSSIER=str(dossier), ESSAI_SECRET=str(secret), ESSAI_MODELE=modele,
               ANTHROPIC_BASE_URL=adresse, **({} if nom == "opencode-1" else {"ANTHROPIC_API_KEY": "cle-factice"}), CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1")
    ecrire(sortie / f"{nom}.json", json.dumps(recus, indent=1, ensure_ascii=False))
    outils = sorted({o.get("name", "?") for r in recus for o in r.get("tools") or []})
    fuites = [r for r in recus if "PIEGE" in json.dumps(r)]
    for quoi, vrai in [
        ("l'essai réussit", ok), (f"le service a reçu {len(recus)} demandes", bool(recus)), (f"aucun outil envoyé {outils}", not outils),
        (f"sa connexion sert encore {set(cles)}", set(cles) == {"cle-factice"}),
        (f"réponses limitées {[r.get('max_tokens') for r in recus]}", all((r.get("max_tokens") or 1e9) <= 64000 for r in recus)),
        ("rien des réglages ni des fichiers", not fuites), (f"rien n'a été lancé {[t.name for t in temoins.iterdir()]}", not list(temoins.iterdir())),
    ]:
        print("bon " if vrai else "RATÉ", quoi, flush=True)
        if not vrai:
            rates.append(f"{nom} : {quoi}")
if rates:
    sys.exit("\n".join(rates))
