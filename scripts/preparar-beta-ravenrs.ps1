# 🧪 Prepara a Beta RavenRS (alexkads/VintageLightbox#51) ao lado do app instalado, no Windows.
# O mesmo roteiro do preparar-beta-ravenrs.sh: código do app instalado (fonte-gpui),
# target-beta próprio, 10 GB livres no mínimo, prova do --versao antes de trocar.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File preparar-beta-ravenrs.ps1 <pasta do app>
#
# Saídas: 0 pronta · 2 sem argumento · 3 pouco disco · 4 código de outra versão
#         5 a compilação falhou · 6 o binário não abriu
param([string]$Destino)
$ErrorActionPreference = "Stop"
if (-not $Destino) { Write-Error "uso: preparar-beta-ravenrs.ps1 <pasta do app>"; exit 2 }
$Casa = if ($env:VLB_CASA) { $env:VLB_CASA } else { Join-Path $env:USERPROFILE ".vintagelightbox" }
$Fonte = if ($env:VLB_FONTE_DA_BETA) { $env:VLB_FONTE_DA_BETA } else { Join-Path $Casa "fonte-gpui" }
$Alvo = Join-Path $Casa "target-beta"

$unidade = (Get-Item $Casa).PSDrive
if ($unidade.Free -lt 10GB) { Write-Host "menos de 10 GB livres: a Beta nao compila agora"; exit 3 }

$manifesto = Join-Path $Fonte "crates\ui-ravenrs\Cargo.toml"
if (-not (Test-Path $manifesto)) { Write-Host "o codigo desta versao nao tem a Beta ($Fonte)"; exit 4 }
$raiz = Get-Content (Join-Path $Fonte "Cargo.toml") -Raw
$versao = if ($raiz -match '(?s)\[workspace\.package\].*?version\s*=\s*"([^"]+)"') { $Matches[1] } else { "" }
if ($env:VLB_VERSAO_DO_APP -and $versao -ne $env:VLB_VERSAO_DO_APP) {
    Write-Host "o codigo em $Fonte e da $versao, e o app e da $($env:VLB_VERSAO_DO_APP)"; exit 4
}

# O motor da Projecao (ravenrs-effects, #63) pede o Rust 1.95; o app de sempre segue no 1.92.
$argumentos = @("build", "--release", "--manifest-path", $manifesto, "--bin", "vintagelightbox-raven")
$rustc = (& rustc --version 2>$null)
if ($rustc -match '^rustc 1\.(\d+)' -and [int]$Matches[1] -lt 95) {
    Write-Host "o Rust daqui e o 1.$($Matches[1]); a Beta usa o 1.95"
    & rustup toolchain install 1.95.0 --profile minimal
    if ($LASTEXITCODE -ne 0) { Write-Host "nao foi possivel instalar o Rust 1.95 para a Beta"; exit 5 }
    $argumentos = @("+1.95.0") + $argumentos
}

Write-Host "compilando a Beta $versao em $Alvo"
$env:CARGO_TARGET_DIR = $Alvo
$env:CARGO_INCREMENTAL = "0"
$processo = Start-Process cargo -ArgumentList $argumentos -NoNewWindow -PassThru
# O "nice" do Windows: o balcao continua com a CPU quando voltar a ele.
try { $processo.PriorityClass = "BelowNormal" } catch { }
$processo.WaitForExit()
if ($processo.ExitCode -ne 0) { Write-Host "a compilacao da Beta falhou"; exit 5 }

$novo = Join-Path $Alvo "release\vintagelightbox-raven.exe"
$resposta = (& $novo --versao 2>$null | Select-Object -First 1)
if ($resposta -ne $versao) { Write-Host "o binario da Beta nao abre (respondeu '$resposta')"; exit 6 }
New-Item -ItemType Directory -Force -Path $Destino | Out-Null
Copy-Item $novo (Join-Path $Destino "vintagelightbox-raven.exe") -Force
Write-Host "Beta $versao pronta em $Destino"
