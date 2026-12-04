#!/usr/bin/env bash
# Holt Physik-Crate und Plaene aus ~/Maritim (Lieferung vom Schullaptop) ins Spiel-Repo.
# Massgeblich ist die Lieferung; hier nichts in physik/ oder assets/plaene/ von Hand aendern.
set -e
cd "$(dirname "$0")/.."
(cd .. && sha256sum --quiet -c SHA256SUMS)
rm -rf physik && mkdir physik && cp -r ../physik/src ../physik/Cargo.toml ../physik/PHYSIK.md physik/
# Lizenz und Hinweise gehoeren zur Lieferung (PolyForm Noncommercial, siehe physik/)
for f in README.md NOTICE LICENSE LICENSE.md LIZENZ.md; do [ -f "../physik/$f" ] && cp "../physik/$f" physik/; done
[ -d ../physik/examples ] && cp -r ../physik/examples physik/
for p in assets/plaene/*.txt; do cp "../Bootsplaene/daten/$(basename "$p")" "$p"; done
grep ^version physik/Cargo.toml
