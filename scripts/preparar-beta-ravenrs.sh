#!/bin/sh
# 🧪 Prepara a Beta RavenRS (alexkads/VintageLightbox#51) ao lado do app instalado.
#
# Chamado pelo próprio app (`crates/ui-gpui/src/beta_ravenrs.rs`) no primeiro
# "Testar agora", em segundo plano e só com o balcão parado. O app de sempre
# não depende disto: a atualização dele continua compilando só o `ui-gpui`, e
# uma Beta que não compila não muda nada para quem não clicou.
#
#   preparar-beta-ravenrs.sh <pasta do app>
#
# - Compila do código que o instalador já baixou (`~/.vintagelightbox/fonte-gpui`),
#   que é o do app instalado: a Beta é sempre da mesma versão que ele.
# - Num `target-beta` próprio, que se apaga sem afetar o app de sempre.
# - Com menos de 10 GB livres, não compila e diz.
# - Prova que o binário abre (`--versao`) antes de pô-lo ao lado do app.
#
# Saídas: 0 pronta · 2 sem argumento · 3 pouco disco · 4 código de outra versão
#         5 a compilação falhou · 6 o binário não abriu
set -eu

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

echo "▸ compilando a Beta $VERSAO em $ALVO"
if ! CARGO_TARGET_DIR="$ALVO" CARGO_INCREMENTAL=0 nice -n 10 \
  cargo build --release --manifest-path "$FONTE/crates/ui-ravenrs/Cargo.toml" --bin vintagelightbox-raven; then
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
cp "$NOVO" "$DESTINO/.vintagelightbox-raven.novo"
chmod 755 "$DESTINO/.vintagelightbox-raven.novo"
mv -f "$DESTINO/.vintagelightbox-raven.novo" "$DESTINO/vintagelightbox-raven"
echo "✅ Beta $VERSAO pronta em $DESTINO"
