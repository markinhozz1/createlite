#!/usr/bin/env bash
# Empacota mod/create_lite.hmod com o cargo-horizon-mod do commit f1bb66f.
# A org horizon-rust não publica o SDK desse commit. O script compila contra
# o checkout local do fork, que é o mesmo truque dos exemplos wasm do jogo:
# o projeto precisa estar dentro da árvore para o `game_tree` achar a API.
set -euo pipefail
export PATH="/usr/local/cargo/bin:${HOME}/.cargo/bin:${PATH}"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HORIZON="${HORIZON_SRC:-}"
COMMIT="f1bb66f353cf67f2aa4665293fc75c8d91186fc7"
STAGE="$HORIZON/mods/create-lite"
if [[ -n "${CARGO_HORIZON_MOD:-}" ]]; then
  TOOL="$CARGO_HORIZON_MOD"
elif command -v cargo-horizon-mod >/dev/null 2>&1; then
  TOOL="$(command -v cargo-horizon-mod)"
else
  TOOL=""
fi

if [[ -z "$HORIZON" || ! -f "$HORIZON/crates/horizon-mod-api/Cargo.toml" ]]; then
  echo "defina HORIZON_SRC com o checkout do fork no commit $COMMIT." >&2
  echo "git clone https://github.com/rdbtCVS/horizon && git checkout $COMMIT" >&2
  exit 1
fi
head="$(git -C "$HORIZON" rev-parse HEAD)"
if [[ "$head" != "$COMMIT" ]]; then
  echo "o checkout está em $head, e o mod foi feito para $COMMIT." >&2
  exit 1
fi
if [[ -z "$TOOL" || ! -x "$TOOL" ]]; then
  echo "compilando cargo-horizon-mod do fork..."
  (cd "$HORIZON" && rustup run 1.99.1 cargo install --path crates/cargo-horizon-mod --locked --force)
  TOOL="$(command -v cargo-horizon-mod)"
fi

rm -rf "$STAGE"
mkdir -p "$STAGE"
cp -a "$ROOT/mod/." "$STAGE/"
# O crate de regras fica fora da árvore do jogo.
python3 -c 'import pathlib,sys; p=pathlib.Path(sys.argv[1]); t=p.read_text(); t=t.replace("create-lite-kinetics = { path = \"../crates/create-lite-kinetics\" }", "create-lite-kinetics = { path = \""+sys.argv[2]+"\" }"); t=t.replace("horizon-mod-api = { path = \".horizon/sdk/api/crates/horizon-mod-api\" }", "horizon-mod-api = { path = \"../../crates/horizon-mod-api\" }"); p.write_text(t)' "$STAGE/Cargo.toml" "$ROOT/crates/create-lite-kinetics"

cd "$STAGE"
# O binário instalado é `cargo-horizon-mod`; o cargo também o acha como subcomando.
"$TOOL" build --wasm

mkdir -p "$ROOT/dist"
cp -f "$STAGE/target/horizon-mod/create_lite.hmod" "$ROOT/dist/create_lite.hmod"
# O [wasm] gravado pelo empacotador fica no manifesto da cópia. Trazemos a
# cópia gerada para o mod, sem o mod.wasm (o hash mora no toml).
cp -f "$STAGE/horizon-mod.toml" "$ROOT/mod/horizon-mod.toml"
echo "hmod: $ROOT/dist/create_lite.hmod"
