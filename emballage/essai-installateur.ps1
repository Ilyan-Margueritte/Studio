# Installe Studio comme le ferait une personne (sans question), s'en sert, le désinstalle.
$ErrorActionPreference = 'Stop'
Remove-Item env:STUDIO_DONNEES -ErrorAction Ignore
$app = "$env:LOCALAPPDATA\Programs\Studio"
$films = "$env:LOCALAPPDATA\Studio\films"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Studio.lnk"

$p = Start-Process sortie\Studio-Installer.exe -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/LOG=installation.log' -PassThru -Wait
if ($p.ExitCode) { Get-Content installation.log; throw "installation : $($p.ExitCode)" }
foreach ($f in "$app\studio.exe", "$app\outils\ffmpeg.exe", $menu) { if (-not (Test-Path $f)) { throw "absent : $f" } }

& "$app\studio-cli.exe" nouveau installe; if ($LASTEXITCODE) { throw 'nouveau' }
& "$app\studio-cli.exe" importer installe exemple-1.mp4; if ($LASTEXITCODE) { throw 'importer' }
if (-not (Test-Path "$films\installe.json")) { throw 'film non écrit' }
# Ce qu'une mise à jour automatique laisse derrière elle.
Set-Content "$app\studio.exe.vieux", "$app\outils\nouveau.dll" 'x'

# Studio ouvert : la désinstallation doit s'arrêter sans rien enlever.
$studio = Start-Process "$app\studio.exe" -ArgumentList '--essai', '30', '--rapport', 'ouvert.json', 'exemple-1.mp4' -PassThru
foreach ($i in 1..40) { $studio.Refresh(); if ($studio.MainWindowTitle -eq 'Studio') { break }; Start-Sleep -Milliseconds 500 }
if ($studio.MainWindowTitle -ne 'Studio') { throw 'fenêtre de Studio introuvable' }
Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
Start-Sleep 10
if ($studio.HasExited) { throw 'Studio fermé avant la fin de la vérification' }
foreach ($f in "$app\studio-cli.exe", "$app\outils\ffmpeg.exe", "$app\unins000.exe", $menu) { if (-not (Test-Path $f)) { throw "enlevé pendant que Studio était ouvert : $f" } }
if (-not $studio.WaitForExit(60000)) { Stop-Process $studio; throw "Studio n'a pas quitté" }

$p = Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
# Le désinstallateur se relance depuis un dossier temporaire : on attend qu'il ait fini.
foreach ($i in 1..60) { if (-not (Test-Path $app)) { break }; Start-Sleep 1 }
if (Test-Path $app) { Get-ChildItem $app -Recurse; throw 'dossier laissé derrière' }
if (Test-Path $menu) { throw 'raccourci laissé derrière' }
if (-not (Test-Path "$films\installe.json")) { throw 'FILM SUPPRIMÉ' }
Remove-Item "$films\installe.json"
'Installateur : installé, lancé, enlevé, film gardé.'
