#!/bin/sh
# 🧪 Prepara a Beta RavenRS (alexkads/VintageLightbox#51) ao lado do app instalado.
#
# Chamado pelo próprio app (`crates/ui-gpui/src/beta_ravenrs.rs`) em segundo
# plano: sozinho, com o balcão parado, para a Beta já estar pronta quando o
# operador clicar (#70), ou na hora, quando ele clica antes disso. O app de
# sempre não depende disto: a atualização dele continua compilando só o
# `ui-gpui`, e uma Beta que não compila não muda nada para quem não clicou.
#
#   preparar-beta-ravenrs.sh <pasta do binário da Beta>
#
# A pasta é a do app de sempre e, no macOS, a de um `.app` só da Beta em
# `~/.vintagelightbox/beta`.
#
# - Compila do código que o instalador já baixou (`~/.vintagelightbox/fonte-gpui`),
#   que é o do app instalado: a Beta é sempre da mesma versão que ele.
# - Num `target-beta` próprio, que se apaga sem afetar o app de sempre.
# - Com menos de 10 GB livres, não compila e diz.
# - Prova que o binário abre (`--versao`) antes de pô-lo ao lado do app.
# - Com `VLB_PID_DO_APP`, para junto com o app que a pediu: o operador que fecha
#   o app não fica com uma compilação órfã na máquina.
#
# Saídas: 0 pronta · 2 sem argumento · 3 pouco disco · 4 código de outra versão
#         5 a compilação falhou · 6 o binário não abriu · 7 o app fechou
#         8 sem o Rust
set -eu

# 🔑 Com que identidade assinar no macOS. Ad-hoc (`-`) muda a cada
#    compilação, e o Porta-chaves trata cada versão como um app novo: volta a
#    pedir a senha do chaveiro (cofre do pós-venda, sessão). Com um certificado
#    Apple Development fixo o requisito designado fica o mesmo em toda versão.
#    Ordem: VLB_ASSINATURA (hash ou nome), depois o Apple Development do time
#    pessoal do dono (DA359TLH2S; nunca o da GlobalSYS), e por fim ad-hoc.
identidade_de_assinatura() {
  if [ -n "${VLB_ASSINATURA:-}" ]; then echo "$VLB_ASSINATURA"; return; fi
  security find-identity -v -p codesigning 2>/dev/null \
    | sed -n 's/^ *[0-9]*) \([0-9A-F]\{40\}\) "\(Apple Development: .*\)"$/\1 \2/p' \
    | while read -r hash nome; do
        if security find-certificate -c "$nome" -p 2>/dev/null \
             | openssl x509 -noout -subject 2>/dev/null | grep -q "OU *= *DA359TLH2S"; then
          echo "$hash"; break
        fi
      done | head -1 | grep . || echo "-"
}

DESTINO="${1:-}"
if [ -z "$DESTINO" ]; then
  echo "uso: $0 <pasta do app>" >&2
  exit 2
fi
CASA="${VLB_CASA:-$HOME/.vintagelightbox}"
FONTE="${VLB_FONTE_DA_BETA:-$CASA/fonte-gpui}"
ALVO="$CASA/target-beta"
ESPERADA="${VLB_VERSAO_DO_APP:-}"

LIVRE_KB="$(df -Pk "$CASA" 2>/dev/null | awk 'NR==2 {print $4}')"
if [ -n "$LIVRE_KB" ] && [ "$LIVRE_KB" -lt $((10 * 1024 * 1024)) ]; then
  echo "❌ menos de 10 GB livres: a Beta não compila agora" >&2
  exit 3
fi

if [ ! -f "$FONTE/crates/ui-ravenrs/Cargo.toml" ]; then
  echo "❌ o código desta versão não tem a Beta ($FONTE)" >&2
  exit 4
fi
VERSAO="$(sed -n '/^\[workspace\.package\]/,/^\[/p' "$FONTE/Cargo.toml" | sed -n 's/^version *= *"\(.*\)"/\1/p' | head -1)"
if [ -n "$ESPERADA" ] && [ "$VERSAO" != "$ESPERADA" ]; then
  echo "❌ o código em $FONTE é da $VERSAO, e o app é da $ESPERADA" >&2
  exit 4
fi

# 🚨 Aberto pelo ícone, o app recebe só `/usr/bin:/bin:/usr/sbin:/sbin`: sem
# isto o `cargo` não é achado, e no macOS a Beta nunca ficava pronta (#70). É o
# mesmo arquivo que o instalador lê.
# shellcheck disable=SC1091
if [ -f "$HOME/.cargo/env" ]; then . "$HOME/.cargo/env"; fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "❌ não há Rust nesta máquina para compilar a Beta" >&2
  exit 8
fi

# 🎞️ O motor da Projeção (ravenrs-effects, #63) pede o Rust 1.95; o app de sempre segue no
# piso 1.92. Com um compilador mais velho, a Beta compila com o 1.95, instalado só para ela.
COMPILADOR=""
MENOR="$(rustc --version 2>/dev/null | sed -n 's/^rustc 1\.\([0-9]*\).*/\1/p')"
if [ -n "$MENOR" ] && [ "$MENOR" -lt 95 ]; then
  echo "▸ o Rust daqui é o 1.$MENOR; a Beta usa o 1.95"
  if ! rustup toolchain install 1.95.0 --profile minimal; then
    echo "❌ não foi possível instalar o Rust 1.95 para a Beta" >&2
    exit 5
  fi
  COMPILADOR="+1.95.0"
fi

# Uma compilação por 4 GiB de memória, a conta do instalador: cada `rustc`
# grande passa de 2 GiB, e é a memória que o balcão perde.
if [ -z "${CARGO_BUILD_JOBS:-}" ]; then
  if [ -r /proc/meminfo ]; then
    MEMORIA_GIB="$(awk '/^MemTotal:/ {print int($2 / 1048576)}' /proc/meminfo)"
  else
    MEMORIA_GIB="$(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1073741824 ))"
  fi
  NUCLEOS="$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1)"
  TRABALHOS=$(( ${MEMORIA_GIB:-0} / 4 ))
  [ "$TRABALHOS" -ge 1 ] || TRABALHOS=1
  if [ "$TRABALHOS" -lt "$NUCLEOS" ]; then
    CARGO_BUILD_JOBS="$TRABALHOS"
    export CARGO_BUILD_JOBS
  fi
fi

echo "▸ compilando a Beta $VERSAO em $ALVO"
CARGO_TARGET_DIR="$ALVO" CARGO_INCREMENTAL=0 nice -n 10 \
  cargo $COMPILADOR build --release --manifest-path "$FONTE/crates/ui-ravenrs/Cargo.toml" --bin vintagelightbox-raven &
FILHO=$!
while kill -0 "$FILHO" 2>/dev/null; do
  if [ -n "${VLB_PID_DO_APP:-}" ] && ! kill -0 "$VLB_PID_DO_APP" 2>/dev/null; then
    echo "▸ o app fechou: a preparação da Beta para" >&2
    # O app põe este script num grupo de processos próprio: o sinal alcança o
    # `cargo` e cada `rustc`. O que já compilou fica no target-beta.
    trap '' TERM
    kill -TERM 0
    exit 7
  fi
  sleep 1
done
if ! wait "$FILHO"; then
  echo "❌ a compilação da Beta falhou" >&2
  exit 5
fi

NOVO="$ALVO/release/vintagelightbox-raven"
RESPOSTA="$("$NOVO" --versao 2>/dev/null | head -1)" || RESPOSTA=""
if [ "$RESPOSTA" != "$VERSAO" ]; then
  echo "❌ o binário da Beta não abre (respondeu '${RESPOSTA:-nada}')" >&2
  exit 6
fi
mkdir -p "$DESTINO"
# 🍎 No macOS a Beta é um app dela, fora do app de sempre (que tem o selo da
# assinatura): sem o Info.plist, o Dock a mostraria sem nome nem ícone.
case "$DESTINO" in
  *.app/Contents/MacOS)
    CONTEUDO="$(dirname "$DESTINO")"
    mkdir -p "$CONTEUDO/Resources"
    cp "$FONTE/empacotamento/icones/icone.icns" "$CONTEUDO/Resources/icone.icns"
    cat > "$CONTEUDO/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>VintageLightbox Beta</string>
	<key>CFBundleDisplayName</key>
	<string>VintageLightbox Beta</string>
	<key>CFBundleIdentifier</key>
	<string>br.com.recordarfotos.vintagelightbox.beta</string>
	<key>CFBundleExecutable</key>
	<string>vintagelightbox-raven</string>
	<key>CFBundleIconFile</key>
	<string>icone.icns</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VERSAO</string>
	<key>CFBundleVersion</key>
	<string>$VERSAO</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST
    ;;
esac
cp "$NOVO" "$DESTINO/.vintagelightbox-raven.novo"
chmod 755 "$DESTINO/.vintagelightbox-raven.novo"
mv -f "$DESTINO/.vintagelightbox-raven.novo" "$DESTINO/vintagelightbox-raven"
case "$DESTINO" in
  *.app/Contents/MacOS)
    codesign --force --sign "$(identidade_de_assinatura)" "${DESTINO%/Contents/MacOS}" >/dev/null 2>&1 \
      || codesign --force --sign - "${DESTINO%/Contents/MacOS}" >/dev/null 2>&1 \
      || echo "⚠️ a Beta ficou sem assinatura" >&2 ;;
esac
echo "✅ Beta $VERSAO pronta em $DESTINO"
