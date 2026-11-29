# Copia dist/create_lite.hmod para horizon-mods de um servidor dedicado do Horizon.
# A pasta do servidor é obrigatória. Exemplo:
#   powershell -ExecutionPolicy Bypass -File scripts\rodar-teste.ps1 -ServerDir C:\caminho\do\servidor

param(
    [Parameter(Mandatory = $true)]
    [string]$ServerDir
)

$ErrorActionPreference = "Stop"
$Repo = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Hmod = Join-Path $Repo "dist\create_lite.hmod"
$Mods = Join-Path $ServerDir "horizon-mods"

if (-not (Test-Path $Hmod)) {
    throw "falta $Hmod. Com o checkout do fork f1bb66f: HORIZON_SRC=<fork> bash scripts/build-hmod.sh"
}
New-Item -ItemType Directory -Force -Path $Mods | Out-Null
Copy-Item $Hmod (Join-Path $Mods "create_lite.hmod") -Force

$Lista = Join-Path $ServerDir "horizon-mods.txt"
$Linha = "mod.create_lite:true"
if (Test-Path $Lista) {
    $texto = Get-Content $Lista -Raw
    if ($texto -notmatch "mod\.create_lite:") {
        Add-Content $Lista $Linha
    }
} else {
    Set-Content $Lista $Linha
}

Write-Host "hmod copiado para $Mods"
Write-Host "na pasta do servidor, confira eula.txt (eula=true) e server.properties, e suba:"
Write-Host "  horizon-client.exe --dedicated --nogui"
Write-Host "no log precisam aparecer:"
Write-Host "  Horizon: wasm mods loaded (1)"
Write-Host "  create_lite: 200 server ticks"
