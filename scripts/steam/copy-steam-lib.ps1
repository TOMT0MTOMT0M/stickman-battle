# Copie la bibliotheque Steam (steam_api64.dll) a cote du pont Godot (sb_godot.dll), pour un duel
# par Steam (spec 003, critere 55 ; ADR 0012, point 6). Windows seulement ; sous Linux :
# copy-steam-lib.sh.
#
# Fichier en ASCII pur, expres sans accents : Windows PowerShell 5.1 lit un script sans BOM dans
# la page de code locale, et certains octets UTF-8 y deviendraient des guillemets.
#
# A lancer depuis la racine du depot, APRES "cargo build -p sb_godot --features steam" :
#
#   powershell -ExecutionPolicy Bypass -File scripts\steam\copy-steam-lib.ps1
#
# (-ExecutionPolicy Bypass ne vaut que pour ce lancement : aucun reglage de Windows ne change.)
# Avec -Build release, la meme chose pour target\release ("cargo build --release ...").
#
# La DLL vient du dossier de build de steamworks-sys (target\<profil>\build\steamworks-sys...\out),
# ou son script de build l'a posee ; elle est copiee dans target\<profil>\, ignore par git. Rien
# n'est telecharge, rien n'est ecrit hors du depot.

param(
    [ValidateSet("debug", "release")]
    [string]$Build = "debug"
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$target = Join-Path $root "target\$Build"
$bridge = Join-Path $target "sb_godot.dll"

# Deux dispositions du dossier de build selon la version de Cargo :
# build\steamworks-sys-<empreinte>\out (ancienne) ou build\steamworks-sys\<empreinte>\out.
$candidates = @(Get-ChildItem -Path (Join-Path $target "build") -Filter "steamworks-sys*" -Directory -ErrorAction SilentlyContinue |
    ForEach-Object { Get-ChildItem -Path $_.FullName -Recurse -Filter "steam_api64.dll" -File -ErrorAction SilentlyContinue } |
    Where-Object { $_.Directory.Name -eq "out" } |
    Sort-Object LastWriteTime -Descending)

if ($candidates.Count -eq 0) {
    Write-Host "steam_api64.dll introuvable dans $target\build\steamworks-sys*."
    Write-Host "Compilez d'abord le pont avec Steam : cargo build -p sb_godot --features steam"
    exit 1
}
if (-not (Test-Path $bridge)) {
    Write-Host "$bridge introuvable : compilez d'abord le pont avec 'cargo build -p sb_godot --features steam'."
    exit 1
}

$source = $candidates[0].FullName
Copy-Item -Path $source -Destination $target -Force
Write-Host "OK, copie : $source"
Write-Host "    vers    $target\steam_api64.dll (a cote de sb_godot.dll)"
exit 0
