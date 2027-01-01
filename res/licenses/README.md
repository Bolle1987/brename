# Lizenztexte für Crates ohne eigene Lizenzdateien

Diese Crates nennen in `Cargo.toml` eine Lizenz, bringen im veröffentlichten Paket aber keinen Lizenztext mit. `scripts/build_package.py` nimmt für sie die Dateien aus diesem Ordner in `brename-THIRD-PARTY-NOTICES.txt` auf (Zuordnung in `LICENSE_FALLBACK`). Die Texte stammen aus dem Repository des Crates, und zwar von dem Commit, den `.cargo_vcs_info.json` im veröffentlichten Crate nennt.

| Ordner | Crates | Quelle |
|---|---|---|
| `accesskit` | accesskit 0.25.2 | https://github.com/AccessKit/accesskit/tree/f3026222559c7f5f46d8f25cb7404de68eb149f0 |
| `clipboard-win` | clipboard-win 5.5.0 | https://github.com/DoumanAsh/clipboard-win/tree/a71229f8eab05000491982a0e6b4b3e66b3e0c6c |
| `egui` | ecolor, eframe, egui, egui-winit, egui_extras, egui_glow, emath, epaint 0.38.1 | https://github.com/emilk/egui/tree/4c9460b644b27168d16fdadf646f4390aab2250f |
| `enum-map` | enum-map 3.1.0, enum-map-derive 1.0.1 | https://codeberg.org/sugar700/enum-map/src/commit/a09d924a4afde4e2864a1df7b1438a5e6cdf3e7e/LICENSES (enum-map-derive: Commit ccf562d340723530d54f7bdfeb1782b4ded803a7, gleiche Texte) |
| `profiling` | profiling 1.0.18 | https://github.com/aclysma/profiling/tree/8271551172eb6fa4cba47369aedd93790c623df9 |

enum-map folgt REUSE: Die Lizenztexte in `LICENSES/` sind Vorlagen ohne Namen, die Urheber stehen als `SPDX-FileCopyrightText` in den Quelldateien. `enum-map/COPYRIGHT.txt` sammelt diese Zeilen aus beiden Crates.

Ändert sich die Version eines dieser Crates, bricht das Paket-Skript ab, bis `LICENSE_FALLBACK` und dieser Ordner zur neuen Version passen; bringt die neue Version selbst Lizenzdateien mit, fällt der Eintrag weg.
