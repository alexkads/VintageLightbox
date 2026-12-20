:<<"::FIM-DO-CMD"
@echo off
rem  VintageLightbox (Zed GPUI) - instalar compilando nesta maquina.
rem
rem  Um arquivo so para os tres sistemas:
rem    Windows ........ baixe e de dois cliques neste arquivo
rem    Linux e macOS .. curl -fsSL https://raw.githubusercontent.com/alexkads/VintageLightbox/main/scripts/instalar-vintagelightbox-gpui.cmd | sh
rem
rem  No Windows, esta parte roda o PowerShell que esta mais abaixo e espera uma
rem  tecla no fim, para a janela nao sumir com a mensagem. O PowerShell vem da
rem  versao mais nova do arquivo no GitHub; sem internet, desta copia. Assim a
rem  copia baixada do Release nunca fica velha.
rem
rem  Gerado por scripts/gerar-instaladores.py - edite scripts/instalador-modelo.cmd.in.
title Instalando o VintageLightbox (Zed GPUI)
setlocal
set "VLB_SCRIPT=%~f0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; try { $t=$null; if ($env:VLB_SECO -ne '1') { try { $t=(Invoke-WebRequest -UseBasicParsing -TimeoutSec 30 'https://raw.githubusercontent.com/alexkads/VintageLightbox/main/scripts/instalar-vintagelightbox-gpui.cmd').Content } catch { } }; if (-not $t) { $t=[IO.File]::ReadAllText($env:VLB_SCRIPT) }; $n=[char]10; $i=$t.IndexOf($n+'#==POWERSHELL=='); if ($i -lt 0) { throw 'instalador invalido: falta o bloco PowerShell' }; $f=$t.IndexOf($n+'#==FIM-POWERSHELL==',$i); if ($f -le $i) { throw 'instalador incompleto' }; Invoke-Expression $t.Substring($i, $f-$i) } catch { Write-Host ''; Write-Host ('X ' + $_) -ForegroundColor Red; exit 1 }"
set "VLB_RESULTADO=%ERRORLEVEL%"
echo.
if not "%VLB_SEM_PAUSA%"=="1" pause
exit /b %VLB_RESULTADO%
::FIM-DO-CMD
#
# VintageLightbox (Zed GPUI) — instalar compilando nesta máquina. Um arquivo só.
#
# 🔧 **Gerado.** Este arquivo sai de `scripts/instalador-modelo.cmd.in` por
#    `python3 scripts/gerar-instaladores.py`. Edite o modelo e gere de novo: o
#    teste `scripts/testar-instalador.py` recusa um arquivo que divirja dele.
#
# 🔑 **Três sistemas, um arquivo** (dono, 2026-09-16: "um único script que faça
#    tudo, sem o usuário de Windows e Linux ter conhecimento de nada"). Cada
#    interpretador lê só a parte dele:
#
#    - o `cmd` (dois cliques no Windows) lê a primeira linha como rótulo, roda o
#      bloco acima e para no `exit /b`;
#    - o `sh` (Linux e macOS) passa pelo bloco acima e pelo do PowerShell como
#      dois *heredocs* entregues ao `:`, que não faz nada, e roda o resto;
#    - o PowerShell recebe do `cmd` só o trecho entre as marcas `#==`.
#
# 🚨 **Fins de linha LF, e o arquivo não usa saltos para rótulos.** O `sh`
#    quebra com CRLF. O `cmd` aceita LF, desde que não precise procurar rótulo
#    (`exit /b` não procura). O `.gitattributes` fixa o LF.
#
# 🚨 **Nenhuma linha do PowerShell pode ser exatamente a marca de fim** do
#    heredoc abaixo, senão o `sh` sai dele antes da hora.
: <<'#==FIM-POWERSHELL=='
#==POWERSHELL==
# 🚨 **Nenhum `exit` aqui.** Este trecho roda por `iex`, e `exit` fecharia a
#    janela junto, sem o operador ler o erro. Falha é `throw`, e quem mostra a
#    mensagem e espera uma tecla é o trecho do `cmd`, lá em cima.
#
# As opções vêm de variáveis de ambiente, porque o `iex` não recebe parâmetros:
#   VLB_VERSAO (padrão main), VLB_DESTINO, VLB_SECO=1, VLB_SO_CONFERIR=1
# 🔑 **`main`, e não `dev`** (dono, 24/set/2026): o balcão é produção, e produção
#    só sai do `main`. O `dev` é onde o trabalho acontece; ele chega ao `main` por
#    `scripts/mains.sh atualizar`, no repositório do e-commerce, e só então aqui.
$Versao  = if ($env:VLB_VERSAO) { $env:VLB_VERSAO } else { "main" }
$Destino = if ($env:VLB_DESTINO) { $env:VLB_DESTINO } else { "$env:LOCALAPPDATA\Programs\VintageLightbox-GPUI" }
$Seco    = $env:VLB_SECO -eq "1"
# 🔧 **Só para o CI** (AppVeyor, 24/set/2026): prepara a máquina inteira, baixa o
#    código e roda `cargo check` em vez de `cargo build`, sem instalar nada. O
#    check roda os build.rs (shaders pelo fxc, LibRaw em C++) e confere todos os
#    tipos, mas nao gera nem liga o binario. A compilacao completa nao cabe nos
#    60 minutos do plano gratuito numa maquina de 2 nucleos; o balcao nunca liga isto.
$SoConferir = $env:VLB_SO_CONFERIR -eq "1"
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"   # o Invoke-WebRequest fica 10x mais lento com a barra

$Repo  = "https://github.com/alexkads/VintageLightbox"
$Casa  = "$env:USERPROFILE\.vintagelightbox"
$Fonte = Join-Path $Casa "fonte-gpui"
$Nome  = "VintageLightbox (Zed GPUI)"

# 🚨 `-gnu`, e não `-msvc`: o `rsraw-sys` compila o LibRaw e recusa o MSVC com
#    `panic!("MSVC is not supported")`. O g++ do MSYS2 é pré-requisito por isso.
$Alvo = "x86_64-pc-windows-gnu"
# 🚨 **O Rust inteiro é `-gnu`, e não só o alvo.** Com o `-msvc` de host (o
#    padrão do rustup), os `build.rs` e as macros são ligados pelo `link.exe` do
#    Visual Studio, que a máquina do balcão não tem. A toolchain `-gnu` traz o
#    próprio ligador, e o Visual Studio deixa de ser preciso.
$Toolchain = "stable-$Alvo"
# A menor versão que as dependências aceitam: a `rust-version` do `hayro`, que
# desenha o fotolivro no visualizador de PDF (10/out/2026). Antes era 1.89, do
# `notify-rust`. Quem está abaixo é atualizado aqui mesmo, pelo rustup.
$RustMinimo = [version]"1.92"

function Diga($t)  { Write-Host "`n> $t" -ForegroundColor Cyan }
function Erro($t)  { Write-Host "X $t" -ForegroundColor Red }
function Aviso($t) { Write-Host "! $t" -ForegroundColor Yellow }
function Ok($t)    { Write-Host "OK $t" -ForegroundColor Green }
function Correr([scriptblock]$bloco) {
    if ($Seco) { Write-Host "   [seco] $bloco"; return }
    # ErrorActionPreference nao intercepta codigos de erro de executaveis no PS 5.1.
    # 🐛 E o contrario: com a saida redirecionada (CI, ou `instalar.cmd > log.txt`),
    #    o PS 5.1 transforma cada linha de stderr do programa em erro, e o "Stop"
    #    derrubava o rustup-init no "info: profile set to minimal" e o cargo no
    #    primeiro "Compiling". Aqui quem decide a falha e so o codigo de saida.
    $antes = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $global:LASTEXITCODE = 0
        # Sem `2>&1`: no console do balcao o stderr continua indo direto para a
        #    tela, com cor e a barra de progresso do cargo.
        & $bloco | Out-Host
    } finally {
        $ErrorActionPreference = $antes
    }
    if ($LASTEXITCODE -ne 0) { throw "comando falhou (codigo $LASTEXITCODE): $bloco" }
}

# O winget vem no Windows 11 e no 10 atualizado, mas falta no LTSC e em
# instalacoes antigas. Sem ele, o erro do PowerShell nao diria o que fazer.
function Precisa-Winget($oque) {
    if (Get-Command winget -ErrorAction SilentlyContinue) { return }
    Erro "para instalar $oque, este instalador usa o winget, e ele nao existe nesta maquina."
    Write-Host "   Instale o 'Instalador de Aplicativo' pela Microsoft Store:"
    Write-Host "   https://apps.microsoft.com/detail/9NBLGGH4NNS1"
    Write-Host "   Ou instale $oque a mao, e depois rode este arquivo de novo."
    if (-not $Seco) { throw "falta o winget" }
}

# ── O que precisa existir antes de compilar ──────────────────────────────────
#
# 🚨 Tudo é conferido antes do `cargo build`. Uma compilação que morre no fim por
#    falta de ferramenta custa meia hora do balcão.
Diga "conferindo o que esta maquina tem"

# 🚨 O `fxc.exe`, do Windows SDK. O `build.rs` do gpui compila os shaders HLSL
#    com ele, e sem ele a compilacao morre com "Failed to find fxc.exe". O SDK
#    nao poe o fxc no PATH; o gpui aceita o caminho por `GPUI_FXC_PATH`.
function Achar-Fxc {
    if ($env:GPUI_FXC_PATH -and (Test-Path $env:GPUI_FXC_PATH)) { return $env:GPUI_FXC_PATH }
    $achado = $null
    # Dentro de try: com "Stop", o where.exe sem resultado derrubaria o script.
    try { $achado = (& where.exe fxc.exe 2>$null | Select-Object -First 1) } catch { }
    if ($achado) { return $achado }
    Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Filter fxc.exe -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\' } |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
$fxc = Achar-Fxc
if (-not $fxc) {
    Aviso "nao achei o fxc.exe (Windows SDK). Instalando pelo winget."
    Precisa-Winget "o Windows SDK"
    Correr { winget install --silent --accept-package-agreements --accept-source-agreements Microsoft.WindowsSDK.10.0.26100 }
    $fxc = Achar-Fxc
}
if (-not $Seco -and -not $fxc) {
    Erro "o fxc.exe continua faltando. Sem ele os shaders do gpui nao compilam."
    Write-Host "   Instale o Windows SDK (https://developer.microsoft.com/windows/downloads/windows-sdk/)"
    Write-Host "   ou aponte GPUI_FXC_PATH para o fxc.exe, e rode este arquivo de novo."
    throw "falta o fxc.exe"
}
if ($fxc) { $env:GPUI_FXC_PATH = $fxc; Ok "fxc.exe: $fxc" }

# O Visual C++ Redistributable (x64). Nao e para compilar: e o que o
# onnxruntime.dll da Microsoft pede para a IA local (Preenchimento) abrir — o
# app o baixa na primeira vez que a IA roda. Sem ele so a IA fica de fora, por
# isso a falta e aviso, nao erro.
function Tem-VCRedist {
    foreach ($chave in "HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64",
                       "HKLM:\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64") {
        $r = Get-ItemProperty $chave -ErrorAction SilentlyContinue
        if ($r -and $r.Installed -eq 1) { return $true }
    }
    return $false
}
if (Tem-VCRedist) {
    Ok "Visual C++ Redistributable (x64)"
} elseif (Get-Command winget -ErrorAction SilentlyContinue) {
    Aviso "nao ha o Visual C++ Redistributable (x64), que a IA local usa. Instalando pelo winget."
    try {
        Correr { winget install --silent --accept-package-agreements --accept-source-agreements Microsoft.VCRedist.2015+.x64 }
    } catch {
        Aviso "o Visual C++ Redistributable nao instalou ($_). O app funciona; so a IA local fica de fora."
        Write-Host "   Para ela: https://aka.ms/vs/17/release/vc_redist.x64.exe"
    }
} else {
    Aviso "nao ha o Visual C++ Redistributable (x64) nem o winget. O app funciona; so a IA local fica de fora."
    Write-Host "   Para ela: https://aka.ms/vs/17/release/vc_redist.x64.exe"
}

# O Rust, pelo rustup. Um `cargo` instalado sem rustup nao serve: a toolchain
# `-gnu` so se escolhe por ele.
$cargoDoUsuario = "$env:USERPROFILE\.cargo\bin"
if (Test-Path (Join-Path $cargoDoUsuario "rustup.exe")) { $env:PATH = "$cargoDoUsuario;$env:PATH" }
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    Aviso "nao ha rustup nesta maquina. Instalando o Rust."
    if (-not $Seco) {
        $init = Join-Path $env:TEMP "rustup-init.exe"
        Invoke-WebRequest -UseBasicParsing "https://win.rustup.rs/x86_64" -OutFile $init
        Correr { & $init -y --no-modify-path --profile minimal --default-host $Alvo --default-toolchain $Toolchain }
        $env:PATH = "$cargoDoUsuario;$env:PATH"
    } else {
        Write-Host "   [seco] baixaria e rodaria rustup-init.exe --default-host $Alvo"
    }
}
function Versao-Do-Rust {
    $v = & rustup run $Toolchain rustc --version 2>$null
    if ($v -match '^rustc (\d+)\.(\d+)') { return [version]"$($Matches[1]).$($Matches[2])" }
    return $null
}
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    $instaladas = @(& rustup toolchain list 2>$null) -join "`n"
    if ($instaladas -notmatch [regex]::Escape($Toolchain)) {
        Aviso "instalando o Rust $Toolchain"
        Correr { rustup toolchain install $Toolchain --profile minimal }
    } elseif ((Versao-Do-Rust) -lt $RustMinimo) {
        Aviso "o Rust desta maquina e anterior ao $RustMinimo. Atualizando."
        Correr { rustup update $Toolchain }
    }
    $versaoRust = Versao-Do-Rust
    if (-not $Seco -and ($null -eq $versaoRust -or $versaoRust -lt $RustMinimo)) {
        Erro "o Rust $Toolchain continua ausente ou anterior ao $RustMinimo."
        Write-Host "   Num terminal: rustup toolchain install $Toolchain"
        throw "Rust ausente ou antigo"
    }
    Ok "Rust: $(& rustup run $Toolchain rustc --version 2>$null)"
}

# O MSYS2 traz as duas ferramentas de C++ que o LibRaw pede. Ele nao poe o
# `mingw64\bin` no PATH do Windows sozinho, entao e procurado no lugar de sempre.
$msys = "C:\msys64"
$mingw = Join-Path $msys "mingw64\bin"
$msysBash = Join-Path $msys "usr\bin\bash.exe"
function Pacote-Msys($pacote, $oque) {
    if (-not (Test-Path $msysBash)) {
        Aviso "nao ha MSYS2 nesta maquina. Instalando pelo winget."
        Precisa-Winget "o MSYS2"
        Correr { winget install --silent --accept-package-agreements --accept-source-agreements MSYS2.MSYS2 }
    }
    Aviso "instalando $oque pelo MSYS2"
    # MSYS2 so suporta atualizacao completa. A primeira passagem pode atualizar
    # o runtime; a segunda abre outro bash e termina os pacotes restantes.
    Correr { & $msysBash -lc "pacman -Syu --noconfirm" }
    Correr { & $msysBash -lc "pacman -Syu --needed --noconfirm $pacote" }
}

# Use o mesmo MinGW de onde serao copiadas as DLLs, mesmo se houver outro no PATH.
if (-not (Test-Path (Join-Path $mingw "g++.exe"))) {
    Pacote-Msys "mingw-w64-x86_64-gcc mingw-w64-x86_64-clang" "o g++ do MinGW e a libclang"
}
$env:PATH = "$mingw;$env:PATH"
if (-not $Seco -and -not (Get-Command g++ -ErrorAction SilentlyContinue)) {
    Erro "o g++ do MinGW continua faltando. Sem ele o LibRaw nao compila."
    Write-Host "   Instale o MSYS2 (https://www.msys2.org) e, no terminal dele:"
    Write-Host "   pacman -S mingw-w64-x86_64-gcc"
    throw "falta o g++ do MinGW"
}
Ok "g++: $((Get-Command g++ -ErrorAction SilentlyContinue).Source)"

# 🚨 Um g++ presente nao e um g++ que compila. Um MSYS2 atualizado pela metade
#    deixa o g++.exe no lugar e o cc1plus sem as DLLs de que depende, e o erro so
#    aparecia no meio do LibRaw, meia hora depois ("error occurred in cc-rs" no
#    fuji_compressed.cpp, Windows do dono, 2026-09-17). Aqui ele compila um
#    arquivo de teste com as mesmas opcoes do LibRaw antes de tudo.
function Testar-Gpp {
    $ErrorActionPreference = "Continue"
    $pasta = Join-Path ([IO.Path]::GetTempPath()) ("vlb-gpp-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $pasta | Out-Null
    try {
        $arquivo = Join-Path $pasta "teste.cpp"
        $codigo = "#include <cstdint>`n#include <thread>`n#include <vector>`nint main() { std::vector<int64_t> v(4); std::thread t([] {}); t.join(); return (int)v.size() - 4; }`n"
        [IO.File]::WriteAllText($arquivo, $codigo)
        $global:LASTEXITCODE = 0
        $saida = & g++ -O3 -m64 -pthread -c $arquivo -o (Join-Path $pasta "teste.o") 2>&1 | Out-String
        return [pscustomobject]@{ Ok = ($LASTEXITCODE -eq 0); Saida = $saida.Trim() }
    } catch {
        return [pscustomobject]@{ Ok = $false; Saida = "$_" }
    } finally {
        Remove-Item -LiteralPath $pasta -Recurse -Force -ErrorAction SilentlyContinue
    }
}
if (-not $Seco) {
    $teste = Testar-Gpp
    if (-not $teste.Ok) {
        Aviso "o g++ do MinGW nao compilou um arquivo de teste:"
        Write-Host $teste.Saida
        Aviso "atualizando o MSYS2 e reinstalando o compilador"
        # Sem --needed: o pacote instalado pode ser justamente o quebrado.
        Correr { & $msysBash -lc "pacman -Syu --noconfirm" }
        Correr { & $msysBash -lc "pacman -Syu --noconfirm" }
        Correr { & $msysBash -lc "pacman -S --noconfirm mingw-w64-x86_64-gcc mingw-w64-x86_64-gcc-libs mingw-w64-x86_64-binutils mingw-w64-x86_64-clang" }
        $teste = Testar-Gpp
        if (-not $teste.Ok) {
            Erro "o g++ do MinGW continua sem compilar:"
            Write-Host $teste.Saida
            Write-Host "   Se a mensagem fala em acesso negado, o antivirus pode estar bloqueando:"
            Write-Host "   em Seguranca do Windows > Protecao contra virus e ameacas > Exclusoes,"
            Write-Host "   adicione $Casa e $msys, e rode este arquivo de novo."
            throw "o g++ do MinGW nao compila"
        }
    }
    Ok "g++ compila"
}

# 🚨 O `windres`. O gpui embute o manifesto do Windows no executavel
#    (`embed-resource`), e com a toolchain `-gnu` quem compila o recurso e o
#    `windres` do MinGW. Ele vem nos binutils, que o gcc do MSYS2 ja traz.
if (-not (Test-Path (Join-Path $mingw "windres.exe"))) {
    Pacote-Msys "mingw-w64-x86_64-binutils" "o windres do MinGW"
}
if (-not $Seco -and -not (Test-Path (Join-Path $mingw "windres.exe"))) {
    Erro "o windres do MinGW continua faltando. Sem ele o manifesto do gpui nao compila."
    Write-Host "   No terminal do MSYS2: pacman -S mingw-w64-x86_64-binutils"
    throw "falta o windres"
}
Ok "windres: $(Join-Path $mingw 'windres.exe')"

# 🚨 A libclang. O `rsraw-sys` gera as ligacoes do LibRaw com o bindgen, que
#    carrega a `libclang.dll`. Sem ela a compilacao morre no meio com "Unable to
#    find libclang". A maquina do GitHub ja traz o LLVM; a do balcao, nao.
$llvm = Join-Path $env:ProgramFiles "LLVM\bin"
$libclang = @($env:LIBCLANG_PATH, $mingw, $llvm) |
    Where-Object { $_ -and (Test-Path (Join-Path $_ "libclang.dll")) } |
    Select-Object -First 1
if (-not $libclang) {
    Pacote-Msys "mingw-w64-x86_64-clang" "a libclang"
    $libclang = $mingw
}
if (-not $Seco -and -not (Test-Path (Join-Path $libclang "libclang.dll"))) {
    Erro "a libclang continua faltando. Sem ela o LibRaw nao compila."
    Write-Host "   No terminal do MSYS2: pacman -S mingw-w64-x86_64-clang"
    throw "falta a libclang"
}
$env:LIBCLANG_PATH = $libclang
# A libclang do MSYS2 depende de outras DLLs da mesma pasta.
if ($libclang -eq $mingw -and ($env:PATH -split ';') -notcontains $mingw) { $env:PATH = "$env:PATH;$mingw" }
Ok "libclang: $libclang"

# ── Baixar o codigo ──────────────────────────────────────────────────────────
Diga "baixando o codigo de $Versao"
$url = if ($Versao -match '^v[0-9]') { "$Repo/archive/refs/tags/$Versao.zip" } else { "$Repo/archive/refs/heads/$Versao.zip" }
if ($Seco) {
    Write-Host "   [seco] baixaria $url para $Fonte"
} else {
    New-Item -ItemType Directory -Force -Path $Casa | Out-Null
    $temporario = Join-Path $Casa ("download-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $temporario | Out-Null
    try {
        $zip = Join-Path $temporario "fonte.zip"
        $aberto = Join-Path $temporario "aberto"
        Invoke-WebRequest -UseBasicParsing $url -OutFile $zip
        Expand-Archive $zip -DestinationPath $aberto
        $nova = (Get-ChildItem $aberto -Directory | Select-Object -First 1).FullName
        if (-not $nova -or -not (Test-Path (Join-Path $nova "crates\ui-gpui\Cargo.toml"))) {
            throw "a versao $Versao nao tem o crates\ui-gpui"
        }
        # O repositorio ainda nao versiona Cargo.lock. Reutilize a resolucao
        # local; o Cargo a ajusta quando os manifestos mudam.
        if (-not (Test-Path (Join-Path $nova "Cargo.lock")) -and (Test-Path (Join-Path $Fonte "Cargo.lock"))) {
            Copy-Item (Join-Path $Fonte "Cargo.lock") (Join-Path $nova "Cargo.lock")
        }
        # O ZIP recria datas. Preserve a arvore anterior se o conteudo nao mudou,
        # para o Cargo nao refazer a compilacao e o LTO sem necessidade.
        function Assinatura-Fonte($pasta) {
            if (-not (Test-Path $pasta)) { return }
            Get-ChildItem $pasta -Recurse -File -Force | ForEach-Object {
                $relativo = $_.FullName.Substring($pasta.Length).Replace('\', '/')
                $relativo + ':' + (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
            } | Sort-Object
        }
        $antes = @(Assinatura-Fonte $Fonte)
        $depois = @(Assinatura-Fonte $nova)
        if ($antes.Count -gt 0 -and -not (Compare-Object $antes $depois)) {
            Ok "codigo sem alteracoes; preservando o cache"
        } else {
            if (Test-Path $Fonte) { Remove-Item -Recurse -Force $Fonte }
            Move-Item $nova $Fonte
        }
    } finally {
        Remove-Item -LiteralPath $temporario -Recurse -Force
    }
    Ok "codigo em $Fonte"
}

# ── Compilar ─────────────────────────────────────────────────────────────────
Diga "compilando (15 a 40 minutos na primeira vez)"
$env:CARGO_TARGET_DIR = Join-Path $Casa "target-gpui"

# O rustfmt so embeleza as ligacoes que o bindgen gera; sem ele sai um aviso
# assustador no meio da compilacao. Falhar aqui nao impede nada.
if (-not $Seco) {
    try {
        $ErrorActionPreference = "Continue"
        & rustup component add rustfmt --toolchain $Toolchain 2>&1 | Out-Null
    } catch { } finally { $ErrorActionPreference = "Stop" }
}

# 🚨 Uma compilacao por 4 GiB de memoria, como no Linux e no macOS: com LTO,
#    cada rustc grande passa de 2 GiB, e o cc-rs do LibRaw soma dezenas de g++.
#    Um CARGO_BUILD_JOBS ja definido vale mais do que esta conta.
function Trabalhos-Pela-Memoria {
    try {
        $gib = [math]::Floor((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
    } catch { return $null }
    $trabalhos = [math]::Max(1, [math]::Floor($gib / 4))
    if ($trabalhos -ge [Environment]::ProcessorCount) { return $null }
    return [pscustomobject]@{ Trabalhos = $trabalhos; Memoria = $gib }
}
if (-not $env:CARGO_BUILD_JOBS) {
    $conta = Trabalhos-Pela-Memoria
    if ($conta) {
        $env:CARGO_BUILD_JOBS = "$($conta.Trabalhos)"
        Ok "compilando $($conta.Trabalhos) de cada vez ($($conta.Memoria) GiB de memoria)"
    }
}

# 🚨 Se falhar, tenta de novo uma vez: sem os restos do LibRaw (um .o pela metade,
#    travado pelo antivirus, derruba a segunda tentativa tambem) e com uma
#    compilacao de cada vez, que e o que sobra quando falta memoria.
$verbo = if ($SoConferir) { "check" } else { "build" }
# 📋 **O cargo diz o que usou** (#103): com `--message-format=json-render-diagnostics`
#    ele escreve no stdout uma linha `compiler-artifact` por unidade, inclusive
#    as que ja estavam prontas, e o progresso e os erros seguem no stderr, na
#    tela. A lista vai para um arquivo ao lado do cache; a faxina le dela. A
#    nova tentativa sobrescreve o arquivo.
$listaApp = Join-Path $env:CARGO_TARGET_DIR "artefatos-app.json"
$listaCli = Join-Path $env:CARGO_TARGET_DIR "artefatos-cli.json"
$compilar = { cargo "+$Toolchain" $verbo --profile instalador --manifest-path (Join-Path $Fonte "Cargo.toml") -p ui-gpui --bin ui-gpui --target $Alvo --message-format=json-render-diagnostics | Set-Content -LiteralPath $listaApp -Encoding UTF8 }
try {
    Correr $compilar
} catch {
    if ($Seco) { throw }
    Aviso "a compilacao falhou. Tentando de novo, uma compilacao de cada vez."
    Get-ChildItem (Join-Path $env:CARGO_TARGET_DIR "$Alvo\instalador\build") -Directory -Filter "rsraw-sys-*" -ErrorAction SilentlyContinue |
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    # 🚨 **E os crates DESTE repositorio saem do cache** (balcao do dono,
    #    18/set/2026): o codigo chegou novo e o cargo compilou a interface contra
    #    um `biblioteca-core` **velho**, guardado no alvo — "no field
    #    `sem_estudio` on type `SessaoFotografica`", com o campo no arquivo ao
    #    lado. O ZIP recria datas, este instalador preserva a arvore quando o
    #    conteudo nao muda, e nesse vaivem o carimbo que o cargo usa para decidir
    #    "isto nao mudou" desencontra do que esta em disco.
    #
    # 🔑 **So os locais**: apagar o carimbo deles recompila os crates da pasta
    #    `crates/` e preserva o caro (wgpu, gpui, LibRaw) — segundos, e nao os
    #    quarenta minutos de uma compilacao do zero.
    $carimbos = Join-Path $env:CARGO_TARGET_DIR "$Alvo\instalador\.fingerprint"
    if (Test-Path $carimbos) {
        foreach ($local in (Get-ChildItem (Join-Path $Fonte "crates") -Directory -ErrorAction SilentlyContinue)) {
            foreach ($padrao in @("$($local.Name)-*", "$($local.Name -replace '-','_')-*")) {
                Get-ChildItem $carimbos -Directory -Filter $padrao -ErrorAction SilentlyContinue |
                    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
        Ok "cache dos crates locais limpo"
    }
    $env:CARGO_BUILD_JOBS = "1"
    try {
        Correr $compilar
    } catch {
        Erro "a compilacao falhou de novo."
        Write-Host "   A mensagem do compilador esta acima, nas linhas 'cargo:warning='."
        Write-Host "   Se ela fala em acesso negado, o antivirus pode estar bloqueando:"
        Write-Host "   em Seguranca do Windows > Protecao contra virus e ameacas > Exclusoes,"
        Write-Host "   adicione $Casa e $msys, e rode este arquivo de novo."
        throw
    }
}
$binario = Join-Path $env:CARGO_TARGET_DIR "$Alvo\instalador\ui-gpui.exe"
if ($Seco) { Write-Host "`n   [seco] nada foi feito."; return }
if ($SoConferir) { Ok "cargo check passou: o codigo compila nesta maquina (nada foi instalado)"; return }
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $binario)) {
    throw "a compilacao falhou, ou nao deixou $binario"
}
$cli = Join-Path $env:CARGO_TARGET_DIR "$Alvo\instalador\vlb.exe"
Correr { cargo "+$Toolchain" build --profile instalador --manifest-path (Join-Path $Fonte "Cargo.toml") -p vlb-controle --bin vlb --target $Alvo --message-format=json-render-diagnostics | Set-Content -LiteralPath $listaCli -Encoding UTF8 }
if (-not (Test-Path $cli)) { throw "a compilacao nao deixou a CLI $cli" }

# -- A Projecao vintage (#99): o motor a parte, que nao segura o app ----------
# O `vintagelightbox-projetor` (`crates/projetor`, workspace proprio) leva o
# RavenRS e pede Rust 1.95. Compila aqui, depois do app, para estar pronto no
# clique; se falhar, o app atualiza do mesmo jeito, e a Projecao so diz que nao
# esta disponivel nesta maquina. O cache fica em `target-projetor`.
$projetor = $null
if (-not $Seco -and (Test-Path (Join-Path $Fonte "crates\projetor\Cargo.toml"))) {
    Diga "compilando a Projecao vintage (na primeira vez, mais 10 a 30 minutos)"
    try {
        $versaoDoRust = (& rustup run $Toolchain rustc --version 2>$null) -replace '^rustc (\d+\.\d+).*', '$1'
        if ($versaoDoRust -and ([version]$versaoDoRust -lt [version]"1.95")) {
            Correr { rustup update $Toolchain }
        }
        $alvoDoProjetor = Join-Path $Casa "target-projetor"
        $antesDoAlvo = $env:CARGO_TARGET_DIR
        $env:CARGO_TARGET_DIR = $alvoDoProjetor
        try {
            $listaProjetor = Join-Path $alvoDoProjetor "artefatos-projetor.json"
            Correr { cargo "+$Toolchain" build --release --manifest-path (Join-Path $Fonte "crates\projetor\Cargo.toml") --bin vintagelightbox-projetor --target $Alvo --message-format=json-render-diagnostics | Set-Content -LiteralPath $listaProjetor -Encoding UTF8 }
        } finally {
            $env:CARGO_TARGET_DIR = $antesDoAlvo
        }
        $candidato = Join-Path $alvoDoProjetor "$Alvo\release\vintagelightbox-projetor.exe"
        if (Test-Path $candidato) {
            $projetor = $candidato
            Ok "Projecao vintage pronta"
        } else {
            Aviso "a Projecao vintage nao compilou; o app atualiza sem ela"
        }
    } catch {
        Aviso "a Projecao vintage nao compilou; o app atualiza sem ela"
    }
}

# ── Conferir o binario novo antes de tocar no instalado ──────────────────────
# 🔑 **O que funciona nao e tocado ate o novo provar que abre** (dono,
#    2026-09-25: "nao pode corromper a aplicacao que ja esta funcionando").
#    `--versao` responde e sai antes de janela, catalogo e rede.
Diga "conferindo o app novo"
# 🐛 **Nao pelo `&`** (balcao, 2026-09-26: "o app novo nao abriu (--versao)"
#    com a compilacao inteira ok). O binario do `instalador` e de janela
#    (`windows_subsystem`), e o PowerShell trata executavel de janela diferente
#    do de console: a resposta pelo pipe podia chegar vazia. O `Start-Process`
#    com a saida em arquivo espera o fim e entrega o que ele escreveu, sempre.
$env:PATH = "$mingw;$env:PATH"
$saidaVersao = Join-Path $env:TEMP "vlb-versao-$PID.txt"
$errosVersao = Join-Path $env:TEMP "vlb-versao-$PID-erros.txt"
$codigoVersao = $null
try {
    $processo = Start-Process -FilePath $binario -ArgumentList "--versao" -NoNewWindow -Wait -PassThru `
        -RedirectStandardOutput $saidaVersao -RedirectStandardError $errosVersao
    $codigoVersao = $processo.ExitCode
} catch {
    $codigoVersao = "nao iniciou: $_"
}
$resposta = if (Test-Path $saidaVersao) { Get-Content $saidaVersao -ErrorAction SilentlyContinue | Select-Object -First 1 } else { $null }
$errosTexto = if (Test-Path $errosVersao) { (Get-Content $errosVersao -ErrorAction SilentlyContinue | Select-Object -Last 15) -join "`n" } else { "" }
Remove-Item $saidaVersao, $errosVersao -Force -ErrorAction SilentlyContinue
if ($codigoVersao -ne 0 -or -not "$resposta".Trim()) {
    # 🔎 O codigo diz o motivo quando nao ha texto: 0xC0000135 e DLL que falta,
    #    0xC0000005 e o processo que caiu antes de responder.
    $codigoTexto = if ($codigoVersao -is [int]) { "{0} (0x{0:X8})" -f $codigoVersao } else { "$codigoVersao" }
    Erro "o app novo nao respondeu a versao. Codigo de saida: $codigoTexto"
    if ($codigoVersao -is [int] -and ($codigoVersao -band 0xFFFFFFFF) -eq 0xC0000135) {
        Write-Host "   Falta uma DLL. Confira se $mingw existe e tem libstdc++-6.dll."
    }
    if ($errosTexto.Trim()) { Write-Host "   O app disse:"; Write-Host $errosTexto }
    throw "o app novo nao abriu (--versao); o instalado continua como estava"
}
Ok "o app novo responde a versao $("$resposta".Trim())"

# ── Faxina do cache ──────────────────────────────────────────────────────────
# 🚨 **O cache crescia a cada atualizacao** (Mac do dono, 11/out/2026: 22 GiB
#    em `deps`, 47 copias de cada crate da casa). O hash no nome do arquivo
#    (`libui_gpui-<hash>.rlib`) muda a cada versao, e o cargo nunca apaga o velho.
#
# 🚨 **A primeira faxina so olhava os crates da casa, e pelo nome da pasta**
#    (#103; balcao de Gramado, 20/12/2026: 13 GiB no cache, 20 copias de
#    `hashbrown` e de `vlb_controle`, cuja pasta e `controle-local`).
#
# 🔑 **Sai o que esta compilacao nao usou, pela lista do proprio cargo.** "As
#    duas mais novas de cada crate" nao serve: varias versoes da mesma crate
#    convivem no build (hashbrown 0.14 e 0.15), e a regra apagaria o que esta
#    em uso. So o hash do binario fica fora da lista (o `filenames` dele aponta
#    para o arquivo copiado para fora de `deps`), por isso os crates da casa,
#    pelo nome do pacote, guardam tambem os dois jogos mais novos.
#    Com `--target`, o cache tem duas pastas de perfil: `<alvo>\instalador` e
#    `instalador` (proc-macros e build scripts, que rodam no hospedeiro).
#
# 🛟 So depois de o app novo provar que abre, so com listas de compilacoes que
#    terminaram bem, e uma faxina que falha nao derruba a instalacao.
function Enxugar-Cache([string[]]$Perfis, [string[]]$Listas) {
    foreach ($lista in $Listas) {
        if (-not (Test-Path -LiteralPath $lista)) { return }
        if (-not (Select-String -LiteralPath $lista -SimpleMatch '"reason":"build-finished","success":true' -Quiet)) { return }
    }
    $usados = @{}
    foreach ($lista in $Listas) {
        foreach ($linha in (Get-Content -LiteralPath $lista)) {
            if ($linha -notmatch '"reason":"(compiler-artifact|build-script-executed)"') { continue }
            foreach ($m in [regex]::Matches($linha, '-([0-9a-f]{16})')) { $usados[$m.Groups[1].Value] = $true }
        }
    }
    if ($usados.Count -eq 0) { return }
    $casa = @{}
    foreach ($pastaDoCrate in (Get-ChildItem (Join-Path $Fonte "crates") -Directory -ErrorAction SilentlyContinue)) {
        $casa[($pastaDoCrate.Name -replace '-', '_')] = $true
        $manifesto = Join-Path $pastaDoCrate.FullName "Cargo.toml"
        if (-not (Test-Path -LiteralPath $manifesto)) { continue }
        $pacote = Select-String -LiteralPath $manifesto -Pattern '^name *= *"(.*)"' | Select-Object -First 1
        if ($pacote) { $casa[($pacote.Matches[0].Groups[1].Value -replace '-', '_')] = $true }
    }
    $apagados = 0
    foreach ($perfil in $Perfis) {
        foreach ($sub in @("deps", "build", ".fingerprint")) {
            $pasta = Join-Path $perfil $sub
            if (-not (Test-Path -LiteralPath $pasta)) { continue }
            $visto = @{}
            foreach ($item in (Get-ChildItem -LiteralPath $pasta -Force | Sort-Object LastWriteTime -Descending)) {
                $m = [regex]::Match($item.Name, '-([0-9a-f]{16})')
                if (-not $m.Success) { continue }
                if ($usados.ContainsKey($m.Groups[1].Value)) { continue }
                $crate = $item.Name.Substring(0, $m.Index)
                if ($sub -eq "deps") { $crate = $crate -replace '^lib', '' }
                $crate = $crate -replace '-', '_'
                if ($casa.ContainsKey($crate)) {
                    $jogo = $item.Name.Remove($m.Index, $m.Length)
                    $visto[$jogo] = 1 + [int]$visto[$jogo]
                    if ($visto[$jogo] -le 2) { continue }
                }
                Remove-Item -LiteralPath $item.FullName -Recurse -Force -ErrorAction SilentlyContinue
                $apagados++
            }
        }
    }
    if ($apagados -gt 0) { Ok "cache enxuto: $apagados itens de compilacoes antigas apagados" }
}
try {
    Enxugar-Cache @((Join-Path $env:CARGO_TARGET_DIR "$Alvo\instalador"), (Join-Path $env:CARGO_TARGET_DIR "instalador")) @($listaApp, $listaCli)
    if ($projetor) {
        Enxugar-Cache @((Join-Path $alvoDoProjetor "$Alvo\release"), (Join-Path $alvoDoProjetor "release")) @($listaProjetor)
    }
} catch {
    Aviso "nao deu para enxugar o cache (segue a instalacao): $_"
}

# ── Instalar ─────────────────────────────────────────────────────────────────
Diga "instalando em $Destino"
New-Item -ItemType Directory -Force -Path $Destino | Out-Null
$exe = Join-Path $Destino "VintageLightbox-GPUI.exe"

# 🔑 **Trocar sem corromper.** Com o app aberto, o Windows nao deixa
#    sobrescrever o .exe nem as DLLs que ele carregou, mas deixa renomear. O
#    instalado vira `.anterior`, o novo entra no lugar, e qualquer falha no
#    meio devolve os anteriores: o que funcionava continua funcionando.
$afastados = @()
function Afastar($arquivo) {
    if (-not (Test-Path $arquivo)) { return }
    $anterior = "$arquivo.anterior"
    Remove-Item $anterior -Force -ErrorAction SilentlyContinue
    if (Test-Path $anterior) { $anterior = "$arquivo.anterior-$(Get-Date -Format yyyyMMddHHmmss)" }
    Move-Item $arquivo $anterior -Force
    $script:afastados += ,@($arquivo, $anterior)
}
try {
    Afastar $exe
    Copy-Item $binario $exe -Force
    Afastar (Join-Path $Destino "vlb.exe")
    Copy-Item $cli (Join-Path $Destino "vlb.exe") -Force
    if ($projetor) {
        Afastar (Join-Path $Destino "vintagelightbox-projetor.exe")
        Copy-Item $projetor (Join-Path $Destino "vintagelightbox-projetor.exe") -Force
    }
    # O executavel liga com as DLLs do MinGW (libstdc++, libgcc, winpthread).
    # Fora do PATH do MSYS2 ele nao abriria, entao elas vao junto.
    foreach ($dll in "libstdc++-6.dll", "libgcc_s_seh-1.dll", "libwinpthread-1.dll") {
        $origem = Join-Path $mingw $dll
        if (Test-Path $origem) {
            Afastar (Join-Path $Destino $dll)
            Copy-Item $origem $Destino -Force
        }
    }
} catch {
    foreach ($par in $afastados) {
        Remove-Item $par[0] -Force -ErrorAction SilentlyContinue
        Move-Item $par[1] $par[0] -Force -ErrorAction SilentlyContinue
    }
    throw "a troca falhou e a versao anterior foi devolvida: $_"
}
Copy-Item (Join-Path $Fonte "empacotamento\icones\icone.ico") (Join-Path $Destino "icone.ico") -Force

$atalho = Join-Path ([Environment]::GetFolderPath("Programs")) "$Nome.lnk"
$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut($atalho)
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $Destino
$lnk.IconLocation = (Join-Path $Destino "icone.ico")
$lnk.Save()

Write-Host ""
Ok "$Nome instalado em $Destino"
Write-Host "   Abra pelo Menu Iniciar: $Nome"
Write-Host ""
Write-Host "   Para atualizar, rode este mesmo comando de novo: a segunda compilacao"
Write-Host "   reaproveita o cache em $env:CARGO_TARGET_DIR."
#==FIM-POWERSHELL==
#
# ── A parte do macOS e do Linux ──────────────────────────────────────────────
#
# 🔑 **Por que compilar na máquina** (dono, 2026-09-16): cada balcão gera o
#    próprio app, e ninguém precisa de instalador assinado nem de CI. O que sai
#    do compilador daqui não tem a marca de quarentena do macOS e abre no
#    primeiro duplo-clique.
#
# 🔑 **Servido pelo `raw.githubusercontent.com`, e não pelo Pages**: o Pages
#    publica por GitHub Actions, e este caminho não pode depender dele.
#
# ⚠️ **É o app GPUI** (`crates/ui-gpui`), o editor nativo do balcão. No macOS
#    ele se chama `VintageLightbox (Zed GPUI).app` (dono, 2026-09-17: o nome
#    diz qual build está aberta), com o identificador do `.dmg`. Um
#    `VintageLightbox.app` antigo, do `.dmg`, não é apagado: some quando o dono
#    o tirar à mão.
#
# 🔑 **No macOS bastam as Command Line Tools**: os shaders Metal são compilados
#    pelo próprio macOS quando o app abre (feature
#    `shaders-em-tempo-de-execucao`), e o Xcode não é preciso.
#
# ⚠️ **Custa tempo e disco.** A primeira compilação leva de 15 a 40 minutos e usa
#    alguns GiB em `~/.vintagelightbox/target-gpui`. As seguintes reaproveitam.
#
# Opções (com `curl | sh`, passe-as depois de `sh -s --`):
#
#     --versao <ref>     branch ou tag a compilar. Padrão: main (produção)
#     --destino <pasta>  onde instalar. Padrão: /Applications (macOS) ou
#                        ~/.local (Linux)
#     --seco             diz o que faria, sem fazer
#     --diagnostico      só o retrato da máquina, para mandar a quem ajuda
#
# 🧾 **Toda instalação deixa um registro** em `~/.vintagelightbox/registros/`,
#    com o retrato da máquina no topo e tudo o que passou pela tela — a saída
#    do cargo inclusive. Quando algo dá errado, a última linha diz qual arquivo
#    mandar (dono, 2026-09-21: *"é melhor atualizar o script de instalação do
#    Linux pra eu trazer informação"*).
#
# Ler antes de rodar:
#
#     curl -fsSL <url> -o instalar.cmd && less instalar.cmd && sh instalar.cmd

set -eu

# 🚨 **O script inteiro é um bloco `{ … }`**, e o `}` está na última linha. O
#    `sh` lê um bloco inteiro antes de executá-lo; sem isso, com `curl | sh`, um
#    erro no meio fazia o `sh` sair enquanto o `curl` ainda escrevia, e a
#    última linha na tela era "curl: Failed writing body".
{
REPO="https://github.com/alexkads/VintageLightbox"
CASA="${VLB_CASA:-$HOME/.vintagelightbox}"
FONTE="$CASA/fonte-gpui"
NOME="VintageLightbox (Zed GPUI)"
# O que a barra de menus e o Dock mostram.
NOME_EXIBIDO="VintageLightbox (Zed GPUI)"
IDENTIFICADOR="br.com.recordarfotos.vintagelightbox"
# No Linux: o nome do binário, do atalho e do ícone.
NOME_LINUX="vintagelightbox-gpui"

# 🔑 `main`, e não `dev`: o balcão é produção (dono, 24/set/2026).
REF="main"; DESTINO=""; SECO=0; DIAGNOSTICO=0
# O passo em que se está — é o que a última linha diz quando algo falha.
PASSO="começando"
REGISTRO=""; TEMPORARIO=""; TEE_PID=""

if [ -t 1 ]; then
  C='\033[1;36m'; V='\033[1;32m'; A='\033[1;33m'; E='\033[1;31m'; N='\033[1m'; Z='\033[0m'
else
  C=''; V=''; A=''; E=''; N=''; Z=''
fi

diga()  { PASSO="$*"; printf "\n${C}▸ %s${Z}\n" "$*"; }
ok()    { printf "${V}✅ %s${Z}\n" "$*"; }
aviso() { printf "${A}⚠️  %s${Z}\n" "$*"; }
erro()  { printf "${E}❌ %s${Z}\n" "$*" >&2; }
correr() { if [ "$SECO" -eq 1 ]; then echo "   [seco] $*"; else "$@"; fi; }

# Acrescenta uma extensão à lista das ligadas do GNOME, sem o Shell saber —
# vale no próximo login. Não duplica, e não mexe se o `gsettings` não existir.
ligar_pelo_gsettings() {
  command -v gsettings >/dev/null 2>&1 || return 1
  atual=$(gsettings get org.gnome.shell enabled-extensions 2>/dev/null) || return 1
  case "$atual" in
    *"'$1'"*) return 0 ;;
    "@as []"|"[]"|"") novo="['$1']" ;;
    *) novo="${atual%]}, '$1']" ;;
  esac
  correr gsettings set org.gnome.shell enabled-extensions "$novo" 2>/dev/null
}

extensao_ativa() {
  gnome-extensions info "$1" 2>/dev/null | grep -q -i -E "(state|estado).*active"
}

# Pede ao Shell que está rodando para instalar a extensão pelo
# extensions.gnome.org. É o único caminho que a carrega sem sair da sessão no
# Wayland: o Shell carrega na hora o que ele mesmo instala. Ele abre um diálogo
# pedindo confirmação, e a cópia vai para ~/.local/share, à frente da do `dnf`.
#
# 🚨 **O `gdbus` responde erro mesmo quando deu certo** (GNOME 50, 2026-09-21):
# "Remote peer disconnected", com a extensão já ACTIVE. Quem decide é o
# `extensao_ativa` depois, e não o código de saída.
carregar_na_sessao() {
  command -v gdbus >/dev/null 2>&1 || return 1
  correr gdbus call --session --timeout 180 --dest org.gnome.Shell.Extensions \
    --object-path /org/gnome/Shell/Extensions \
    --method org.gnome.Shell.Extensions.InstallRemoteExtension "$1" >/dev/null 2>&1 || true
  extensao_ativa "$1"
}

# A ajuda mora aqui, e não é lida do arquivo: com `curl | sh` o script não
# existe em disco.
ajuda() {
  cat <<AJUDA
VintageLightbox (Zed GPUI) — compila e instala nesta máquina (macOS ou Linux).

  curl -fsSL https://raw.githubusercontent.com/alexkads/VintageLightbox/main/scripts/instalar-vintagelightbox-gpui.cmd | sh

Opções (com curl | sh, depois de \`sh -s --\`):
  --versao <ref>     branch ou tag. Padrão: main
  --destino <pasta>  onde instalar. Padrão: /Applications ou ~/.local
  --seco             diz o que faria, sem compilar nem instalar
  --diagnostico      só o retrato desta máquina, para mandar a quem ajuda
  --ajuda            isto aqui

AJUDA
}

faltou() { erro "$1 precisa de um valor. Ex.: $1 ${2}"; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --versao)    [ $# -ge 2 ] || faltou --versao dev; REF="$2"; shift 2 ;;
    --versao=*)  REF="${1#*=}"; shift ;;
    --destino)   [ $# -ge 2 ] || faltou --destino ~/Apps; DESTINO="$2"; shift 2 ;;
    --destino=*) DESTINO="${1#*=}"; shift ;;
    --seco)      SECO=1; shift ;;
    --diagnostico) DIAGNOSTICO=1; shift ;;
    -h|--ajuda|--help) ajuda; exit 0 ;;
    *) erro "opção desconhecida: $1"; echo "   as que existem: --versao, --destino, --seco, --diagnostico, --ajuda"; exit 1 ;;
  esac
done

[ -n "$REF" ] || { erro "a versão não pode ser vazia."; exit 1; }

SISTEMA="$(uname -s)"
case "$SISTEMA" in
  Darwin|Linux) : ;;
  *) erro "sistema desconhecido. No Windows, dê dois cliques neste arquivo."; exit 1 ;;
esac

# ── O retrato da máquina, e o registro ────────────────────────────────────────
#
# 🔑 **Tudo o que ajuda a entender uma instalação que deu errado, num lugar
#    só.** Cada linha é tolerante: um comando que não existe nesta máquina vira
#    "—", e nada aqui pode derrubar a instalação.
uma_linha() { r=$("$@" 2>/dev/null | head -1) || true; echo "${r:-—}"; }
# O Shell só procura extensões ao entrar na sessão: a que o `dnf` pôs depois
# está no disco e ele responde que "não existe". É o caso que mais se confunde.
estado_da_bandeja() {
  u=appindicatorsupport@rgcjonas.gmail.com
  r=$(gnome-extensions info "$u" 2>/dev/null | grep -i -E '(enabled|habilitada|state|estado):' | tr -s ' \n' ' ' | sed 's/^ //') || true
  if [ -n "$r" ]; then echo "$r"
  elif [ -d "${VLB_EXTENSOES_GNOME:-/usr/share/gnome-shell/extensions}/$u" ] \
       || [ -d "$HOME/.local/share/gnome-shell/extensions/$u" ]; then
    echo "no disco, mas o Shell desta sessão não a conhece — sair e entrar na sessão"
  else
    echo "não instalada"
  fi
}
retrato() {
  echo "── retrato da máquina ─────────────────────────────────────────────"
  echo "data:            $(date '+%Y-%m-%d %H:%M:%S %z')"
  echo "instalador:      instalar-vintagelightbox-gpui.cmd · versão pedida: $REF"
  echo "sistema:         $(uname -srm)"
  if [ "$SISTEMA" = "Darwin" ]; then
    echo "macOS:           $(uma_linha sw_vers -productVersion)"
  elif [ -r "${VLB_OS_RELEASE:-/etc/os-release}" ]; then
    # shellcheck disable=SC1090
    echo "distribuição:    $(. "${VLB_OS_RELEASE:-/etc/os-release}" 2>/dev/null; echo "${PRETTY_NAME:-?}")"
  fi
  echo "área de trabalho: ${XDG_CURRENT_DESKTOP:-—} · sessão: ${XDG_SESSION_TYPE:-—} · WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-—} · DISPLAY=${DISPLAY:-—}"
  if command -v gnome-shell >/dev/null 2>&1; then
    echo "gnome-shell:     $(uma_linha gnome-shell --version)"
    echo "extensão AppIndicator: $(estado_da_bandeja)"
    echo "extensões ligadas: $(uma_linha gsettings get org.gnome.shell enabled-extensions)"
  fi
  echo "núcleos:         $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo —)"
  if [ -r /proc/meminfo ]; then
    echo "memória:         $(awk '/^MemTotal:/ {printf "%.1f GiB", $2/1048576}' /proc/meminfo)"
  elif command -v sysctl >/dev/null 2>&1; then
    echo "memória:         $(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1073741824 )) GiB"
  fi
  # O `df` na casa, ou no HOME enquanto ela não existe — o retrato não cria nada.
  if [ -d "$CASA" ]; then ONDE="$CASA"; else ONDE="$HOME"; fi
  echo "disco livre em $ONDE: $(df -h "$ONDE" 2>/dev/null | awk 'NR==2 {print $4}')"
  echo "rustc:           $(uma_linha rustc --version)"
  echo "rustup:          $(uma_linha rustup show active-toolchain)"
  echo "CARGO_BUILD_JOBS: ${CARGO_BUILD_JOBS:-—} · LIBCLANG_PATH: ${LIBCLANG_PATH:-—}"
  if [ "$SISTEMA" = "Linux" ]; then
    echo "libclang:        $(ldconfig -p 2>/dev/null | grep -o 'libclang[^ ]*\.so[^ ]*' | head -1 || true)"
    if command -v pkg-config >/dev/null 2>&1; then
      for LIB in x11 xcb xkbcommon xkbcommon-x11 wayland-client xcursor xrandr xi \
                 fontconfig freetype2 alsa openssl vulkan dbus-1 libsecret-1; do
        printf "  %-15s %s\n" "$LIB" "$(pkg-config --modversion "$LIB" 2>/dev/null || echo FALTA)"
      done
    else
      echo "pkg-config:      FALTA"
    fi
    echo "GPU:             $(lspci 2>/dev/null | grep -i -E 'vga|3d|display' | tr '\n' ';' || true)"
    echo "Vulkan:          $(vulkaninfo --summary 2>/dev/null | grep -i 'deviceName' | tr -s ' ' | tr '\n' ';' || true)"
    echo "OpenGL:          $(glxinfo -B 2>/dev/null | grep -i 'renderer string' || true)"
  fi
  echo "cache do cargo:  $(du -sh "$CASA/target-gpui" 2>/dev/null | cut -f1 || true)"
  echo "────────────────────────────────────────────────────────────────────"
}

if [ "$DIAGNOSTICO" -eq 1 ]; then
  retrato
  exit 0
fi

# 🧾 **Tudo o que passa pela tela vai também para o registro**, pelo `tee`
#    atrás de um FIFO — o jeito POSIX de duplicar a saída do próprio script
#    (sem `bash`, sem `script`). O código de saída não muda: quem sai é o
#    script, e o `tee` só é esperado para não perder as últimas linhas.
#
# ⚠️ **Com `--seco`, não**: ele promete não gravar nada no disco.
REGISTROS="$CASA/registros"
if [ "$SECO" -eq 0 ] && mkdir -p "$REGISTROS" 2>/dev/null && command -v mkfifo >/dev/null 2>&1; then
  REGISTRO="$REGISTROS/instalacao-$(date +%Y%m%d-%H%M%S).log"
  retrato > "$REGISTRO" 2>&1 || true
  CANO="$REGISTROS/.cano.$$"
  rm -f "$CANO"
  if mkfifo "$CANO" 2>/dev/null; then
    tee -a "$REGISTRO" < "$CANO" &
    TEE_PID=$!
    exec > "$CANO" 2>&1
    rm -f "$CANO"
  fi
  # Os dez mais novos ficam; o resto é só espaço em disco.
  # shellcheck disable=SC2012
  ls -t "$REGISTROS"/instalacao-*.log 2>/dev/null | tail -n +11 | while read -r VELHO; do
    rm -f "$VELHO"
  done
fi

# 🚨 **Uma saída só, para tudo o que precisa acontecer no fim**: apagar o
#    download pela metade e dizer onde está o registro. Se alguém trocar este
#    `trap 0` por outro, o registro para de ser anunciado — e é justamente na
#    falha que ele importa.
ao_sair() {
  CODIGO_DA_SAIDA=$?
  [ -n "$TEMPORARIO" ] && rm -rf "$TEMPORARIO"
  if [ -n "$REGISTRO" ]; then
    if [ "$CODIGO_DA_SAIDA" -ne 0 ]; then
      printf "\n${E}❌ parou em: %s (código %s)${Z}\n" "$PASSO" "$CODIGO_DA_SAIDA"
      printf "   ${N}Mande este arquivo para quem está ajudando:${Z}\n   %s\n" "$REGISTRO"
    else
      printf "\n   registro desta instalação: %s\n" "$REGISTRO"
    fi
  fi
  if [ -n "$TEE_PID" ]; then
    exec >&- 2>&-
    wait "$TEE_PID" 2>/dev/null || true
  fi
  exit "$CODIGO_DA_SAIDA"
}
trap ao_sair 0
trap 'exit 130' INT
trap 'exit 143' TERM

# ── O que precisa existir antes de compilar ───────────────────────────────────
#
# 🚨 Tudo é conferido **antes** do `cargo build`: uma compilação de meia hora que
#    morre no fim por falta de biblioteca é o pior desfecho possível.
diga "conferindo o que esta máquina tem"

# O `diff` não entra aqui: ele só decide se o código baixado é igual ao da vez
# anterior, para não recompilar à toa, e o Fedora mínimo não o traz. Sem ele o
# código é trocado sempre, e a instalação segue.
for f in curl tar; do
  command -v "$f" >/dev/null 2>&1 || { erro "falta '$f'."; exit 1; }
done

# A menor versão que as dependências aceitam: a `rust-version` do `hayro`, que
# desenha o fotolivro no visualizador de PDF (10/out/2026). Antes era 1.89, do
# `notify-rust`. Quem está abaixo é atualizado aqui mesmo, pelo rustup.
RUST_MINIMO_MAIOR=1; RUST_MINIMO_MENOR=92

rust_serve() {
  command -v rustc >/dev/null 2>&1 || return 1
  # shellcheck disable=SC2046
  set -- $(rustc --version 2>/dev/null | sed -n 's/^rustc \([0-9]*\)\.\([0-9]*\).*/\1 \2/p')
  [ $# -eq 2 ] || return 1
  [ "$1" -gt "$RUST_MINIMO_MAIOR" ] || { [ "$1" -eq "$RUST_MINIMO_MAIOR" ] && [ "$2" -ge "$RUST_MINIMO_MENOR" ]; }
}

# 🚨 A libclang. O `rsraw-sys` gera as ligações do LibRaw com o bindgen, que
#    carrega a `libclang.so`. Sem ela a compilação morre no meio com "Unable to
#    find libclang".
tem_libclang() {
  for f in "${LIBCLANG_PATH:-/nenhum}"/libclang*.so* /usr/lib/llvm-*/lib/libclang*.so* \
           /usr/lib/*-linux-gnu/libclang*.so* /usr/lib64/libclang*.so* /usr/lib/libclang*.so*; do
    [ -e "$f" ] && return 0
  done
  return 1
}

# `--features` a mais no build; só o GPUI no macOS usa.
RECURSOS=""
if [ "$SISTEMA" = "Darwin" ]; then
  # 🔑 **Sem Xcode** (dono, 2026-09-17: *"não posso depender do xcode"*). O
  #    GPUI compilava os shaders Metal no build, com o `metal` do Xcode, que não
  #    vem nas Command Line Tools. Com a feature `shaders-em-tempo-de-execucao`
  #    quem os compila é o Metal do próprio macOS, quando o app abre. O build
  #    precisa só do compilador de C++ e da libclang.
  if ! xcrun -f clang++ >/dev/null 2>&1; then
    erro "faltam as Command Line Tools do Xcode (o compilador de C++)."
    echo "   Instale com:  xcode-select --install"
    echo "   Depois rode este script de novo. O Xcode inteiro não é preciso."
    exit 1
  fi
  ok "Command Line Tools: $(xcode-select -p)"
  RECURSOS="--features shaders-em-tempo-de-execucao"
else
  # 🔑 O que o GPUI abre no Linux (X11, Wayland, teclado, fontes, Vulkan), o
  #    chaveiro do `keyring` (D-Bus e Secret Service), o TLS do atualizador e o
  #    clang do LibRaw. A lista é a do CI (`.github/workflows/instaladores.yml`),
  #    sem as ferramentas do AppImage, que aqui não se monta. Cada peça é
  #    conferida por si; faltando qualquer uma, a lista inteira é pedida ao
  #    gerenciador, que pula o que já existe.
  FALTA=""
  command -v pkg-config >/dev/null 2>&1 || FALTA="$FALTA pkg-config"
  command -v c++ >/dev/null 2>&1 || FALTA="$FALTA compilador-de-C++"
  # PTP não é um disco montado: o app usa o gphoto2 para detectar a câmera e
  # o gio/GVfs para as URIs camera:/ e gphoto2:// escolhidas pelo usuário.
  command -v gphoto2 >/dev/null 2>&1 || FALTA="$FALTA gphoto2"
  command -v gio >/dev/null 2>&1 || FALTA="$FALTA gio"
  # `gio` sozinho não basta: é o backend `gvfsd-gphoto2` que transforma a
  # câmera PTP em uma pasta navegável. O nome do pacote muda entre as famílias
  # de distribuição, por isso conferimos tanto o binário quanto o gerenciador
  # de pacotes. VLB_PTP_BACKEND_OK só existe nos testes automatizados.
  tem_backend_ptp() {
    [ "${VLB_PTP_BACKEND_OK:-}" = 1 ] && return 0
    for BIN in /usr/lib/gvfs/gvfsd-gphoto2 /usr/libexec/gvfsd-gphoto2 \
               /lib/gvfs/gvfsd-gphoto2 /libexec/gvfsd-gphoto2; do
      [ -x "$BIN" ] && return 0
    done
    if command -v dpkg-query >/dev/null 2>&1; then
      dpkg-query -W -f='${db:Status-Status}' gvfs-backends 2>/dev/null | grep -qx installed && return 0
    fi
    if command -v rpm >/dev/null 2>&1; then
      rpm -q gvfs-gphoto2 2>/dev/null >/dev/null && return 0
    fi
    if command -v pacman >/dev/null 2>&1; then
      pacman -Q gvfs 2>/dev/null >/dev/null && return 0
    fi
    return 1
  }
  tem_backend_ptp || FALTA="$FALTA backend-ptp-gvfs"
  for LIB in x11 xcb xkbcommon xkbcommon-x11 wayland-client xcursor xrandr xi \
             fontconfig freetype2 alsa openssl vulkan dbus-1 libsecret-1; do
    pkg-config --exists "$LIB" 2>/dev/null || FALTA="$FALTA $LIB"
  done
  tem_libclang || FALTA="$FALTA libclang"

  # O `mesa-vulkan-drivers` é o que faz o Vulkan achar a placa de vídeo; sem um
  # driver Vulkan a janela do GPUI não abre, mesmo com tudo compilado.
  PACOTES_APT="build-essential pkg-config curl clang libclang-dev libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev wayland-protocols libxcursor-dev libxrandr-dev libxi-dev libfontconfig1-dev libfreetype6-dev libasound2-dev libssl-dev libvulkan-dev mesa-vulkan-drivers libdbus-1-dev libsecret-1-dev gphoto2 gvfs-backends libgphoto2-6"
  PACOTES_DNF="gcc-c++ pkgconf-pkg-config curl diffutils clang clang-devel libX11-devel libxcb-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel wayland-protocols-devel libXcursor-devel libXrandr-devel libXi-devel fontconfig-devel freetype-devel alsa-lib-devel openssl-devel vulkan-loader-devel mesa-vulkan-drivers dbus-devel libsecret-devel gphoto2 gvfs-gphoto2 libgphoto2"
  PACOTES_PACMAN="base-devel curl clang libx11 libxcb libxkbcommon libxkbcommon-x11 wayland wayland-protocols libxcursor libxrandr libxi fontconfig freetype2 alsa-lib openssl vulkan-icd-loader dbus libsecret gphoto2 gvfs libgphoto2"
  PACOTES_A_MAO="libx11, libxcb, libxkbcommon e libxkbcommon-x11, wayland, libxcursor, libxrandr, libxi, fontconfig, freetype, alsa, openssl, vulkan (loader e driver), dbus e libsecret, gphoto2, gio/GVfs e libgphoto2, todos na versão dev, mais clang e libclang (dev)"
  conferir_depois() {
    for LIB in xkbcommon vulkan dbus-1; do
      pkg-config --exists "$LIB" 2>/dev/null || { erro "a biblioteca $LIB continua faltando depois da instalação."; exit 1; }
    done
    for BIN in gphoto2 gio; do
      command -v "$BIN" >/dev/null 2>&1 || { erro "o comando $BIN continua faltando depois da instalação."; exit 1; }
    done
    tem_backend_ptp || { erro "o backend PTP do GVfs continua faltando depois da instalação."; exit 1; }
  }
  resumo_linux() {
    ok "xkbcommon $(pkg-config --modversion xkbcommon 2>/dev/null || echo 'a instalar'), Vulkan $(pkg-config --modversion vulkan 2>/dev/null || echo 'a instalar')"
  }

  if [ -n "$FALTA" ]; then
    aviso "faltam bibliotecas de desenvolvimento:$FALTA"
    # Como root (um contêiner, por exemplo) não há `sudo`, nem precisa.
    if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
    if [ -n "$SUDO" ] && ! command -v sudo >/dev/null 2>&1; then
      erro "não há 'sudo' nesta máquina para instalar os pacotes."
      echo "   Peça a quem administra a máquina para instalar os pacotes da lista acima,"
      echo "   ou rode este script como root."
      exit 1
    fi
    # 🚨 **Fedora imutável** (Silverblue, Kinoite, Bazzite): o sistema é uma
    #    imagem, e o `dnf install` recusa. Os pacotes entram pelo `rpm-ostree`
    #    e só valem depois de reiniciar, então o script para e diz o comando.
    # VLB_OSTREE existe para o teste.
    if [ -e "${VLB_OSTREE:-/run/ostree-booted}" ]; then
      erro "este Linux é imutável (Fedora Silverblue, Kinoite, Bazzite…): os pacotes não entram pelo dnf."
      echo "   Rode este comando, reinicie o computador e rode este script de novo:"
      echo "   sudo rpm-ostree install --idempotent $PACOTES_DNF"
      exit 1
    fi
    # 🚨 **A distribuição decide, e não o comando que existe.** O Fedora tem um
    #    pacote `apt` que instala o `apt-get` sem repositório nenhum: procurado
    #    primeiro, ele respondia "Unable to locate package" a toda a lista
    #    (máquina do Igor, Fedora, 2026-09-17). VLB_OS_RELEASE existe para o teste.
    GERENCIADOR=""
    # shellcheck disable=SC1090
    DISTRO="$(. "${VLB_OS_RELEASE:-/etc/os-release}" 2>/dev/null && echo " ${ID:-} ${ID_LIKE:-} ")" || DISTRO=""
    case "$DISTRO" in
      *" fedora "*|*" rhel "*|*" centos "*|*" rocky "*|*" almalinux "*|*" nobara "*|*" ultramarine "*)
        command -v dnf >/dev/null 2>&1 && GERENCIADOR=dnf ;;
      *" debian "*|*" ubuntu "*)
        command -v apt-get >/dev/null 2>&1 && GERENCIADOR=apt ;;
      *" arch "*)
        command -v pacman >/dev/null 2>&1 && GERENCIADOR=pacman ;;
    esac
    if [ -z "$GERENCIADOR" ]; then
      if command -v dnf >/dev/null 2>&1; then GERENCIADOR=dnf
      elif command -v pacman >/dev/null 2>&1; then GERENCIADOR=pacman
      elif command -v apt-get >/dev/null 2>&1; then GERENCIADOR=apt
      fi
    fi
    if [ "$GERENCIADOR" = apt ]; then
      # 🚨 `update` antes: numa máquina recém-instalada a lista de pacotes é a
      #    do dia da imagem, e o `install` responde "Unable to locate package".
      INSTALAR="${SUDO:+$SUDO }apt-get update && ${SUDO:+$SUDO }env DEBIAN_FRONTEND=noninteractive apt-get install -y $PACOTES_APT"
    elif [ "$GERENCIADOR" = dnf ]; then
      INSTALAR="${SUDO:+$SUDO }dnf install -y $PACOTES_DNF"
    elif [ "$GERENCIADOR" = pacman ]; then
      INSTALAR="${SUDO:+$SUDO }pacman -Syu --needed --noconfirm $PACOTES_PACMAN"
    else
      erro "não reconheci o gerenciador de pacotes desta distribuição."
      echo "   Instale o equivalente a: $PACOTES_A_MAO,"
      echo "   e um compilador de C++. Depois rode este script de novo."
      exit 1
    fi
    [ -n "$SUDO" ] && echo "   Instalando os pacotes (pede a senha de administrador):"
    echo "   $INSTALAR"
    if [ "$SECO" -eq 1 ]; then
      echo "   [seco] não instalei nada"
    # 🚨 `</dev/null`: com `curl | sh`, a entrada é o resto deste script, e o
    #    `apt` que lesse dela o engoliria. O `sudo` pede a senha pelo terminal.
    elif ! sh -c "$INSTALAR" </dev/null; then
      erro "a instalação dos pacotes falhou."
      echo "   Se a senha foi recusada, esta conta não pode instalar programas: peça a"
      echo "   quem administra a máquina para rodar o comando acima, e rode este script de novo."
      exit 1
    fi
    if [ "$SECO" -eq 0 ]; then
      conferir_depois
      tem_libclang || { erro "a libclang continua faltando depois da instalação."; exit 1; }
    fi
  fi
  resumo_linux
  ok "libclang: $(tem_libclang && echo presente || echo 'a instalar')"

  # 🔑 **O GNOME não mostra ícone de bandeja sem uma extensão**, e o app vai
  #    para a bandeja ao minimizar e ao fechar com envio pendente. O Ubuntu traz
  #    a extensão ligada (`ubuntu-appindicators`); o Fedora, não. Sem ela o app
  #    continua rodando, mas o ícone não aparece. Só se instala pelo `dnf`: nas
  #    outras distribuições o script avisa e segue.
  EXTENSAO=appindicatorsupport@rgcjonas.gmail.com
  # VLB_EXTENSOES_GNOME existe para o teste.
  EXTENSOES="${VLB_EXTENSOES_GNOME:-/usr/share/gnome-shell/extensions}"
  case "${XDG_CURRENT_DESKTOP:-}" in
    *GNOME*)
      if [ -d "$EXTENSOES/$EXTENSAO" ] \
         || [ -d "$HOME/.local/share/gnome-shell/extensions/$EXTENSAO" ] \
         || [ -d "$EXTENSOES/ubuntu-appindicators@ubuntu.com" ]; then
        :
      elif command -v dnf >/dev/null 2>&1 && [ ! -e "${VLB_OSTREE:-/run/ostree-booted}" ]; then
        aviso "o GNOME não mostra o ícone da bandeja sem a extensão AppIndicator — instalando"
        if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
        correr ${SUDO:+$SUDO} dnf install -y gnome-shell-extension-appindicator </dev/null \
          || aviso "não consegui instalar a extensão; o app funciona, mas sem o ícone da bandeja."
      else
        aviso "o GNOME não mostra o ícone da bandeja sem a extensão AppIndicator."
        echo "   Instale a 'AppIndicator and KStatusNotifierItem Support' pelo gerenciador de"
        echo "   extensões. Sem ela o app funciona, mas o ícone da bandeja não aparece."
      fi
      if [ -d "$EXTENSOES/$EXTENSAO" ] && command -v gnome-extensions >/dev/null 2>&1; then
        if gnome-extensions info "$EXTENSAO" 2>/dev/null | grep -q -i -E "(enabled|state).*(yes|active|enabled)"; then
          ok "extensão da bandeja do GNOME: ligada"
        else
          # Ligada agora, ela só aparece depois de sair e entrar de novo na
          # sessão: o GNOME no Wayland não recarrega extensões com a sessão aberta.
          #
          # 🚨 **Recém-instalada pelo `dnf`, o `enable` falha** (Fedora 44,
          # 2026-09-21): o GNOME Shell no Wayland só descobre extensões novas
          # ao entrar na sessão, e responde que ela não existe. A lista das
          # ligadas mora no dconf (`org.gnome.shell enabled-extensions`), e
          # gravá-la ali não depende do Shell: ela liga no próximo login.
          #
          # Por isso, se o Shell não a conhece, pedimos a ele mesmo que a
          # instale (`carregar_na_sessao`) — e o login fica só de reserva.
          if correr gnome-extensions enable "$EXTENSAO" 2>/dev/null \
             && { [ "$SECO" -eq 1 ] || extensao_ativa "$EXTENSAO"; }; then
            ok "extensão da bandeja do GNOME: ligada"
          elif ligar_pelo_gsettings "$EXTENSAO"; then
            echo "   O GNOME vai pedir para instalar a extensão da bandeja: clique em Instalar."
            if [ "$SECO" -eq 0 ] && carregar_na_sessao "$EXTENSAO"; then
              ok "extensão da bandeja do GNOME: ligada, sem sair da sessão"
            else
              aviso "extensão da bandeja ligada: saia e entre de novo na sessão para o ícone aparecer."
            fi
          else
            aviso "não consegui ligar a extensão da bandeja por aqui."
            echo "   Abra o app Extensões e ligue 'AppIndicator and KStatusNotifierItem Support'."
          fi
        fi
      fi
      ;;
  esac
fi

# O Rust, pelo rustup, sem privilégio nenhum (tudo em ~/.cargo e ~/.rustup).
#
# 🚨 O `~/.cargo/env` é lido **sempre**, e não só quando falta `cargo`: ele põe o
#    rustup à frente no PATH. Sem isso, um `cargo` antigo da distribuição (o do
#    `apt` fica anos atrás) ganharia, e a compilação morreria no meio.
# shellcheck disable=SC1091
if [ -f "$HOME/.cargo/env" ]; then . "$HOME/.cargo/env"; fi
if ! rust_serve; then
  if command -v rustup >/dev/null 2>&1; then
    aviso "o Rust desta máquina é anterior ao $RUST_MINIMO_MAIOR.$RUST_MINIMO_MENOR — atualizando pelo rustup"
    correr rustup toolchain install stable --profile minimal
    correr rustup default stable
  else
    if command -v rustc >/dev/null 2>&1; then
      aviso "o Rust desta máquina ($(rustc --version)) é antigo e não veio do rustup — instalando o rustup ao lado (em ~/.cargo, sem sudo)"
    else
      aviso "não há Rust nesta máquina — instalando o rustup (em ~/.cargo, sem sudo)"
    fi
    if [ "$SECO" -eq 0 ]; then
      # `-y` também responde "sim" quando já há um Rust fora do rustup.
      curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal >/dev/null
      # shellcheck disable=SC1091
      . "$HOME/.cargo/env"
    else
      echo "   [seco] curl https://sh.rustup.rs | sh -s -- -y"
    fi
  fi
fi
if rust_serve; then
  ok "Rust: $(rustc --version)"
elif [ "$SECO" -eq 1 ]; then
  aviso "Rust ausente ou antigo (modo seco)"
else
  erro "o Rust continua ausente ou anterior ao $RUST_MINIMO_MAIOR.$RUST_MINIMO_MENOR."
  echo "   Rode:  rustup update stable   e depois este script de novo."
  exit 1
fi

# ── Baixar o código ───────────────────────────────────────────────────────────
#
# Valide o download numa pasta temporária antes de substituir o código anterior.
diga "baixando o código de $REF"
case "$REF" in
  v[0-9]*) URL="$REPO/archive/refs/tags/$REF.tar.gz" ;;
  *)       URL="$REPO/archive/refs/heads/$REF.tar.gz" ;;
esac
correr mkdir -p "$CASA"
if [ "$SECO" -eq 1 ]; then
  echo "   [seco] baixaria e validaria $URL antes de atualizar $FONTE"
else
  # O download pela metade é apagado pelo `ao_sair`, se algo falhar.
  TEMPORARIO="$(mktemp -d "$CASA/download.XXXXXX")"
  mkdir "$TEMPORARIO/fonte"
  # Separe curl e tar: o sh nao oferece pipefail, e tar pode aceitar um arquivo
  # completo mesmo quando o transporte termina com erro.
  if ! curl --connect-timeout 30 --retry 3 -fsSL "$URL" -o "$TEMPORARIO/fonte.tar.gz"; then
    erro "não consegui baixar $URL"
    exit 1
  fi
  tar -xz -f "$TEMPORARIO/fonte.tar.gz" -C "$TEMPORARIO/fonte" --strip-components=1
  [ -f "$TEMPORARIO/fonte/crates/ui-gpui/Cargo.toml" ] || { erro "a versão $REF não tem o crates/ui-gpui."; exit 1; }
  # Cargo.lock nao e versionado neste repositorio; preserve a resolucao local.
  if [ ! -f "$TEMPORARIO/fonte/Cargo.lock" ] && [ -f "$FONTE/Cargo.lock" ]; then
    cp "$FONTE/Cargo.lock" "$TEMPORARIO/fonte/Cargo.lock"
  fi
  if [ -d "$FONTE" ] && command -v diff >/dev/null 2>&1 && diff -qr "$FONTE" "$TEMPORARIO/fonte" >/dev/null 2>&1; then
    ok "código sem alterações; preservando o cache"
  else
    rm -rf "$FONTE"
    mv "$TEMPORARIO/fonte" "$FONTE"
  fi
  rm -rf "$TEMPORARIO"
  TEMPORARIO=""
  ok "código em $FONTE"
fi

# ── Compilar ──────────────────────────────────────────────────────────────────
#
# `--bin ui-gpui`, e só ele: com `lto = true`, cada binário linka o programa
# inteiro, e a máquina do balcão não tem RAM sobrando.
diga "compilando (15 a 40 minutos na primeira vez)"
CARGO_TARGET_DIR="$CASA/target-gpui"
export CARGO_TARGET_DIR

# 🚨 **Uma compilação por 4 GiB de memória.** O cargo abre uma por núcleo, e
#    com `lto = true` e `codegen-units = 1` cada `rustc` grande passa de 2 GiB.
#    Num Fedora com 8 GiB e 4 núcleos o `rustc` do gpui morreu por falta de
#    memória (`signal: 9, SIGKILL`); com 2 de cada vez, morreu o do ui-gpui. Um CARGO_BUILD_JOBS
#    já definido vale mais do que esta conta.
if [ -z "${CARGO_BUILD_JOBS:-}" ]; then
  MEMORIA_GIB=""
  if [ -r /proc/meminfo ]; then
    MEMORIA_GIB="$(awk '/^MemTotal:/ {print int($2 / 1048576)}' /proc/meminfo)"
  elif command -v sysctl >/dev/null 2>&1; then
    MEMORIA_GIB="$(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1073741824 ))"
  fi
  NUCLEOS="$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1)"
  case "$MEMORIA_GIB:$NUCLEOS" in
    *[!0-9:]*|:*|*:) : ;;
    *)
      TRABALHOS=$(( MEMORIA_GIB / 4 ))
      [ "$TRABALHOS" -ge 1 ] || TRABALHOS=1
      if [ "$TRABALHOS" -lt "$NUCLEOS" ]; then
        CARGO_BUILD_JOBS="$TRABALHOS"
        export CARGO_BUILD_JOBS
        ok "compilando $TRABALHOS de cada vez (${MEMORIA_GIB} GiB de memória, $NUCLEOS núcleos)"
      fi ;;
  esac
fi

# 📋 **O cargo diz o que usou** (#103). Com `--message-format=json-render-diagnostics`
#    ele escreve no stdout uma linha `compiler-artifact` por unidade da
#    compilação, inclusive as que já estavam prontas (`"fresh":true`), e a tela
#    segue igual: o progresso e os erros continuam no stderr, já formatados. A
#    lista vai para um arquivo ao lado do cache, e é ela que a faxina lê.
#    Uso: compilar_listando <arquivo.json> cargo build …
compilar_listando() {
  LISTA="$1"
  shift
  if [ "$SECO" -eq 1 ]; then
    echo "   [seco] $* --message-format=json-render-diagnostics"
    return 0
  fi
  mkdir -p "$(dirname "$LISTA")"
  "$@" --message-format=json-render-diagnostics > "$LISTA"
}

# O código de saída do cargo chega a quem chamou (o despachante e os testes o
# conferem).
# shellcheck disable=SC2086
# `--profile instalador`: thin LTO e 16 unidades (ver o `Cargo.toml`) — a
# compilação na máquina do balcão, e não o pacote distribuído.
if compilar_listando "$CARGO_TARGET_DIR/artefatos-app.json" cargo build --profile instalador --manifest-path "$FONTE/Cargo.toml" -p ui-gpui --bin ui-gpui $RECURSOS; then
  :
else
  CODIGO=$?
  erro "a compilação falhou."
  echo "   Se a mensagem acima fala em 'signal: 9' ou 'SIGKILL', faltou memória. Feche"
  echo "   outros programas e rode de novo com uma compilação de cada vez:"
  echo "   curl -fsSL https://raw.githubusercontent.com/alexkads/VintageLightbox/main/scripts/instalar-vintagelightbox-gpui.cmd | CARGO_BUILD_JOBS=1 sh"
  exit "$CODIGO"
fi

BINARIO="$CARGO_TARGET_DIR/instalador/ui-gpui"
if [ "$SECO" -eq 0 ] && [ ! -x "$BINARIO" ]; then
  erro "a compilação terminou mas não há binário em $BINARIO"
  exit 1
fi
if ! compilar_listando "$CARGO_TARGET_DIR/artefatos-cli.json" cargo build --profile instalador --manifest-path "$FONTE/Cargo.toml" -p vlb-controle --bin vlb; then
  erro "a compilação da CLI falhou; o app instalado continua como estava"
  exit 1
fi
CLI="$CARGO_TARGET_DIR/instalador/vlb"
if [ "$SECO" -eq 0 ] && [ ! -x "$CLI" ]; then
  erro "a compilação não deixou a CLI em $CLI"
  exit 1
fi
VERSAO="$(sed -n '/^\[workspace\.package\]/,/^\[/p' "$FONTE/Cargo.toml" 2>/dev/null | sed -n 's/^version *= *"\(.*\)"/\1/p' | head -1)"
[ -n "$VERSAO" ] || VERSAO="0.0.0"

# ── A Projeção vintage (#99): o motor à parte, que não segura o app ───────────
# 🎞️ O `vintagelightbox-projetor` (`crates/projetor`, workspace próprio) leva o
#    RavenRS e pede Rust 1.95. Compila aqui, depois do app, para estar pronto no
#    clique; **se falhar, o app atualiza do mesmo jeito**, e a Projeção só diz
#    que não está disponível nesta máquina. O cache fica em `target-projetor`.
PROJETOR=""
if [ "$SECO" -eq 0 ] && [ -f "$FONTE/crates/projetor/Cargo.toml" ]; then
  diga "compilando a Projeção vintage (na primeira vez, mais 10 a 30 minutos)"
  COMPILADOR_DO_PROJETOR=""
  MENOR_DO_RUST="$(rustc --version 2>/dev/null | sed -n 's/^rustc 1\.\([0-9]*\).*/\1/p')"
  if [ -n "$MENOR_DO_RUST" ] && [ "$MENOR_DO_RUST" -lt 95 ]; then
    if rustup toolchain install 1.95.0 --profile minimal >/dev/null 2>&1; then
      COMPILADOR_DO_PROJETOR="+1.95.0"
    fi
  fi
  # shellcheck disable=SC2086
  if compilar_listando "$CASA/target-projetor/artefatos-projetor.json" \
      env CARGO_TARGET_DIR="$CASA/target-projetor" cargo $COMPILADOR_DO_PROJETOR build --release \
      --manifest-path "$FONTE/crates/projetor/Cargo.toml" --bin vintagelightbox-projetor; then
    CANDIDATO="$CASA/target-projetor/release/vintagelightbox-projetor"
    if [ -x "$CANDIDATO" ] && "$CANDIDATO" --versao >/dev/null 2>&1; then
      PROJETOR="$CANDIDATO"
      ok "Projeção vintage pronta"
    else
      aviso "a Projeção vintage compilou mas não abriu; o app atualiza sem ela"
    fi
  else
    aviso "a Projeção vintage não compilou; o app atualiza sem ela"
  fi
fi

# ── Conferir o binário novo antes de tocar no instalado ───────────────────────
# 🔑 **O que funciona não é tocado até o novo provar que abre** (dono,
#    2026-09-25: "não pode corromper a aplicação que já está funcionando").
#    `--versao` responde e sai antes de janela, catálogo e rede.
if [ "$SECO" -eq 0 ]; then
  diga "conferindo o app novo"
  RESPOSTA="$("$BINARIO" --versao 2>/dev/null | head -1)"
  if [ -z "$RESPOSTA" ]; then
    erro "o app novo não abriu (--versao); o instalado continua como estava"
    exit 1
  fi
  echo "   o app novo responde a versão $RESPOSTA"
fi

# ── Faxina do cache ───────────────────────────────────────────────────────────
# 🚨 **O cache crescia a cada atualização** (Mac do dono, 11/out/2026: 22 GiB em
#    `target-gpui/instalador/deps`, 47 cópias de cada crate da casa). O hash
#    no nome do arquivo (`libui_gpui-<hash>.rlib`) muda a cada versão, então
#    cada compilação deixa um jogo novo ao lado do anterior, e o cargo nunca
#    apaga o velho.
#
# 🚨 **A primeira faxina (11/out) só olhava os crates da casa, e pelo nome da
#    pasta** (#103). No balcão de Gramado, em 20/12/2026: 13 GiB em
#    `target-gpui/instalador`, 11,5 deles em `deps`; 20 cópias de `hashbrown`
#    e de `vlb_controle` (a pasta `controle-local` tem o pacote `vlb-controle`,
#    e o nome da pasta nunca casava); só a atualização de 07/12, que trouxe
#    gpui e wgpu novos, somou 3,1 GiB que ninguém mais lê.
#
# 🔑 **Sai o que esta compilação não usou, pela lista do próprio cargo**
#    (`compilar_listando`). Não dá para guardar "as duas mais novas de cada
#    crate": várias versões da mesma crate convivem no mesmo build (hashbrown
#    0.14 e 0.15, por exemplo), e a regra apagaria o que está em uso, com
#    recompilação a cada versão. Todo hash de `deps`, `build` e `.fingerprint`
#    em uso aparece na lista, menos o do binário, cujo `filenames` aponta para o
#    arquivo copiado para fora de `deps`. Por isso os crates da casa (pelo nome
#    do pacote) guardam também os dois jogos mais novos fora da lista: o
#    binário desta versão e o da anterior.
#
# 🛟 Só depois de o app novo provar que abre, só com as listas de compilações
#    que terminaram bem (`build-finished` com `success`), e uma faxina que falha
#    não derruba a instalação. As dependências usadas ficam: são elas o cache
#    que poupa os 15 a 40 minutos.
#    Uso: enxugar_cache <pasta do perfil> <lista.json>…
enxugar_cache() {
  PERFIL_DO_CACHE="$1"
  shift
  [ -d "$PERFIL_DO_CACHE" ] || return 0
  for LISTA in "$@"; do
    grep -q '"reason":"build-finished","success":true' "$LISTA" 2>/dev/null || return 0
  done
  USADOS="$(grep -hE '"reason":"(compiler-artifact|build-script-executed)"' "$@" | grep -oE -- '-[0-9a-f]{16}' | sort -u | tr '\n' ' ')"
  [ -n "$USADOS" ] || return 0
  LOCAIS=""
  for MANIFESTO in "$FONTE"/crates/*/Cargo.toml; do
    [ -f "$MANIFESTO" ] || continue
    PASTA_DO_CRATE="$(dirname "$MANIFESTO")"
    PACOTE="$(sed -n 's/^name *= *"\(.*\)"/\1/p' "$MANIFESTO" | head -1)"
    LOCAIS="$LOCAIS $(basename "$PASTA_DO_CRATE" | tr '-' '_') $(printf '%s' "$PACOTE" | tr '-' '_')"
  done
  APAGADOS=0
  for SUB in deps build .fingerprint; do
    [ -d "$PERFIL_DO_CACHE/$SUB" ] || continue
    VELHOS="$( (cd "$PERFIL_DO_CACHE/$SUB" && ls -At) 2>/dev/null | awk -v usados="$USADOS" -v locais="$LOCAIS" -v pasta="$SUB" '
      BEGIN {
        n = split(usados, lista, " "); for (i = 1; i <= n; i++) usado[substr(lista[i], 2)] = 1
        n = split(locais, lista, " "); for (i = 1; i <= n; i++) if (lista[i] != "") casa[lista[i]] = 1
        hash = "-"; for (i = 0; i < 16; i++) hash = hash "[0-9a-f]"
      }
      {
        if (!match($0, hash)) next
        h = substr($0, RSTART + 1, 16)
        if (h in usado) next
        crate = substr($0, 1, RSTART - 1)
        if (pasta == "deps") sub(/^lib/, "", crate)
        gsub(/-/, "_", crate)
        if (crate in casa) {
          jogo = substr($0, 1, RSTART - 1) substr($0, RSTART + RLENGTH)
          if (++visto[jogo] <= 2) next
        }
        print
      }')" || VELHOS=""
    [ -n "$VELHOS" ] || continue
    printf '%s\n' "$VELHOS" | while IFS= read -r VELHO; do
      [ -n "$VELHO" ] && rm -rf "${PERFIL_DO_CACHE:?}/$SUB/$VELHO"
    done || true
    APAGADOS=$((APAGADOS + $(printf '%s\n' "$VELHOS" | wc -l)))
  done
  if [ "$APAGADOS" -gt 0 ]; then
    ok "cache enxuto: $APAGADOS itens de compilações antigas apagados ($(du -sh "$(dirname "$PERFIL_DO_CACHE")" 2>/dev/null | cut -f1 || true) agora em $(basename "$(dirname "$PERFIL_DO_CACHE")"))"
  fi
}
if [ "$SECO" -eq 0 ]; then
  enxugar_cache "$CARGO_TARGET_DIR/instalador" "$CARGO_TARGET_DIR/artefatos-app.json" "$CARGO_TARGET_DIR/artefatos-cli.json" || true
  if [ -n "$PROJETOR" ]; then
    enxugar_cache "$CASA/target-projetor/release" "$CASA/target-projetor/artefatos-projetor.json" || true
  fi
fi

# ── Instalar ──────────────────────────────────────────────────────────────────
if [ "$SISTEMA" = "Darwin" ]; then
  [ -n "$DESTINO" ] || { if [ -w /Applications ]; then DESTINO="/Applications"; else DESTINO="$HOME/Applications"; fi; }
  APP="$CASA/$NOME.app"
  diga "montando $NOME.app"
  if [ "$SECO" -eq 1 ]; then
    echo "   [seco] montaria $APP e copiaria para $DESTINO"
    exit 0
  fi
  rm -rf "$APP"
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
  cp "$BINARIO" "$APP/Contents/MacOS/ui-gpui"
  cp "$CLI" "$APP/Contents/MacOS/vlb"
  if [ -n "$PROJETOR" ]; then cp "$PROJETOR" "$APP/Contents/MacOS/vintagelightbox-projetor"; fi
  cp "$FONTE/empacotamento/icones/icone.icns" "$APP/Contents/Resources/icone.icns"
  # 🔑 O identificador é o mesmo do `.dmg` (`empacotamento/packager.toml`): é
  #    por ele que o macOS lembra as permissões já concedidas ao app GPUI.
  cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>English</string>
	<key>CFBundleDisplayName</key>
	<string>$NOME_EXIBIDO</string>
	<key>CFBundleExecutable</key>
	<string>ui-gpui</string>
	<key>CFBundleIconFile</key>
	<string>icone.icns</string>
	<key>CFBundleIdentifier</key>
	<string>$IDENTIFICADOR</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>$NOME_EXIBIDO</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VERSAO</string>
	<key>CFBundleVersion</key>
	<string>$(date +%Y%m%d.%H%M%S)</string>
	<key>CSResourcesFileMapped</key>
	<true/>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.photography</string>
	<key>LSMinimumSystemVersion</key>
	<string>10.15</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>© 2026 RecordarFotos</string>
</dict>
</plist>
PLIST
  # Assinatura ad-hoc: não vem da Apple, mas dá ao app uma identidade estável
  # para o macOS pendurar as permissões.
  codesign --force --sign - "$APP" >/dev/null 2>&1 \
    || aviso "não consegui assinar ad-hoc — o macOS vai repetir os pedidos de permissão."
  mkdir -p "$DESTINO"
  # 🔑 **Trocar sem corromper.** O novo vai ao lado com outro nome; o
  #    instalado vira `.anterior`; o novo entra por renomeação. Se algo falhar
  #    no meio, o anterior volta ao lugar.
  NOVO_APP="$DESTINO/.$NOME.app.novo"
  rm -rf "$NOVO_APP"
  ditto "$APP" "$NOVO_APP" || { rm -rf "$NOVO_APP"; erro "não consegui copiar o app novo; o instalado continua como estava"; exit 1; }
  rm -rf "$DESTINO/$NOME.app.anterior"
  if [ -d "$DESTINO/$NOME.app" ]; then
    mv "$DESTINO/$NOME.app" "$DESTINO/$NOME.app.anterior" \
      || { rm -rf "$NOVO_APP"; erro "não consegui afastar o app instalado; ele continua como estava"; exit 1; }
  fi
  if ! mv "$NOVO_APP" "$DESTINO/$NOME.app"; then
    [ -d "$DESTINO/$NOME.app.anterior" ] && mv "$DESTINO/$NOME.app.anterior" "$DESTINO/$NOME.app"
    erro "a troca falhou e a versão anterior foi devolvida"
    exit 1
  fi
  printf "\n${V}✅ %s %s instalado em %s${Z}\n\n" "$NOME" "$VERSAO" "$DESTINO"
  printf "   ${N}Abra pelo Launchpad, ou:${Z}  open -a \"%s\"\n" "$NOME"
else
  [ -n "$DESTINO" ] || DESTINO="$HOME/.local"
  diga "instalando em $DESTINO"
  if [ "$SECO" -eq 1 ]; then
    echo "   [seco] copiaria o binário para $DESTINO/bin e criaria o atalho do menu"
    exit 0
  fi
  mkdir -p "$DESTINO/bin" "$DESTINO/share/applications" "$DESTINO/share/icons/hicolor/256x256/apps"
  install -m 755 "$CLI" "$DESTINO/bin/.vlb.novo"
  mv -f "$DESTINO/bin/.vlb.novo" "$DESTINO/bin/vlb"
  if [ -n "$PROJETOR" ]; then
    if install -m 755 "$PROJETOR" "$DESTINO/bin/.vintagelightbox-projetor.novo"; then
      mv -f "$DESTINO/bin/.vintagelightbox-projetor.novo" "$DESTINO/bin/vintagelightbox-projetor"
    else
      aviso "não consegui copiar a Projeção vintage; o app segue sem ela"
    fi
  fi
  # 🔑 **Trocar sem corromper.** O novo é copiado ao lado; o instalado fica
  #    como `.anterior`; o novo entra por `mv`, que é atômico no mesmo disco —
  #    não há instante sem app. O app aberto segue com o arquivo antigo.
  NOVO_BIN="$DESTINO/bin/.$NOME_LINUX.novo"
  install -m 755 "$BINARIO" "$NOVO_BIN" \
    || { rm -f "$NOVO_BIN"; erro "não consegui copiar o app novo; o instalado continua como estava"; exit 1; }
  if [ -f "$DESTINO/bin/$NOME_LINUX" ]; then
    cp -p "$DESTINO/bin/$NOME_LINUX" "$DESTINO/bin/$NOME_LINUX.anterior" 2>/dev/null || true
  fi
  mv -f "$NOVO_BIN" "$DESTINO/bin/$NOME_LINUX" \
    || { rm -f "$NOVO_BIN"; erro "a troca falhou; o instalado continua como estava"; exit 1; }
  cp "$FONTE/empacotamento/icones/256x256.png" "$DESTINO/share/icons/hicolor/256x256/apps/$NOME_LINUX.png"
  cat > "$DESTINO/share/applications/$NOME_LINUX.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=VintageLightbox (Zed GPUI)
Comment=Editor de fotos da RecordarFotos
Exec=$DESTINO/bin/$NOME_LINUX
Icon=$NOME_LINUX
StartupWMClass=$NOME_LINUX
Categories=Graphics;Photography;
Terminal=false
DESKTOP
  command -v update-desktop-database >/dev/null 2>&1 \
    && update-desktop-database "$DESTINO/share/applications" >/dev/null 2>&1 || true
  printf "\n${V}✅ %s %s instalado${Z}\n\n" "VintageLightbox (Zed GPUI)" "$VERSAO"
  printf "   ${N}Abra pelo menu de aplicativos, ou:${Z}  %s\n" "$DESTINO/bin/$NOME_LINUX"
fi

echo
echo "   Para atualizar, rode este mesmo comando de novo: a segunda compilação"
echo "   reaproveita o cache em $CARGO_TARGET_DIR."
echo "   Apagar o cache é seguro:  rm -rf \"$CARGO_TARGET_DIR\""
}
