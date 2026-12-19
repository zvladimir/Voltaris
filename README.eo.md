# Voltaris

[English](README.md) · [Русский](README.ru.md) · **Esperanto**

[![CI](https://github.com/zvladimir/Voltaris/actions/workflows/ci.yml/badge.svg)](https://github.com/zvladimir/Voltaris/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/zvladimir/Voltaris?include_prereleases)](https://github.com/zvladimir/Voltaris/releases)

Labortabla ilo por **sistemnivela dezajno kaj analizo de elektro-proviza arbo** (aŭtoj, satelitoj, serviloj, enkorpigitaj/PCB-sistemoj).
Desegnu fontojn, konvertilojn, protektojn kaj ŝargojn kiel blok-skematon, poste kalkulu funkcipunkton, rulu transiran simuladon, faru parametro-balaojn kaj trovu malfortajn lokojn.

> Voltaris modelas elektro-distribuon je blok-nivelo. Ĝi ne anstataŭas detalan SPICE-modeladon je komponanta nivelo.

![Voltaris — skema redaktilo kaj kalkulrezultoj](docs/screenshots/screenshot-1.png)

<details>
<summary>Pli da ekrankopioj</summary>

![Voltaris-ekrankopio 2](docs/screenshots/screenshot-2.png)

![Voltaris-ekrankopio 3](docs/screenshots/screenshot-3.png)

</details>

## Kial Voltaris

- **Vidu la tutan elektro-provizan arbon**, ne nur unu konvertilon.
- **Unu projekto, pluraj kontroloj**: statika funkcipunkto, transira konduto, scenaroj/balaoj.
- **Praktika inĝeniera laborfluo**: redaktebla blok-modelo, trovitaj problemoj, projektdosieroj.

## Trajtoj

- **Blok-skema redaktilo** por elektro-sistemoj: fontoj, konvertiloj, ŝargoj, protektoj, juntoj, dratoj.
- **Kalkulo de funkcipunkto**: nodaj tensioj, branĉaj kurentoj, perdoj kaj efikeco tra la tuta arbo.
- **Transira simulado** per la enkonstruita solvilo ([`voltaris-solver`](https://github.com/zvladimir/voltaris-solver)) aŭ laŭvole per ngspice.
- **Scenaroj, parametro-balaoj kaj ŝarg-tempolinioj** por kompari funkciajn kondiĉojn.
- **Analizo de malfortaj lokoj** laŭ kalkulaj/simulaj rezultoj.
- **MCP-servilo (laŭvola)**: AI-agento povas legi/kalkuli/redakti la nun malfermitan projekton per iloj; ŝanĝoj videblas en la aplikaĵo kaj estas malfareblaj.
- **Projektdosieroj**: `.voltaris` (RON), pretaj ekzemploj en [`examples/`](examples/README.eo.md).
- **Lokalizita UI/helpo**: angla, rusa, Esperanto.

## Elŝuto (rekomendita)

Elŝutu Voltaris el **[GitHub Releases](https://github.com/zvladimir/Voltaris/releases/latest)**. Ĉiuj versioj funkcias sen instalado de Voltaris.

- **Windows x64** — lanĉu la dosieron `.exe`. Bezonatas Microsoft Edge WebView2 Runtime.
- **Linux x86_64** — elektu la dosieron `.AppImage` (bezonatas FUSE 2) aŭ la ordinaran programdosieron (bezonatas WebKitGTK 4.1 kaj GTK 3). Anstataŭigu `DOSIERO` per la nomo de la elŝutita dosiero kaj rulu `chmod +x DOSIERO`, poste `./DOSIERO`.
- **macOS (Apple Silicon kaj Intel)** — malpaku la universalan arkivon `.zip` kaj malfermu `Voltaris.app`.

La dosiero `SHA256SUMS` enhavas la kontrolsumojn de ĉiuj kvar dosieroj. Windows kaj macOS povas peti konfirmon ĉe la unua lanĉo. Apple ne atestis la aplikaĵon por macOS.

## Rapida komenco

1. Elŝutu eldonon (aŭ konstruu el fontkodo malsupre).
2. Lanĉu Voltaris.
3. Malfermu ekzemplon: [`examples/rover.voltaris`](examples/rover.voltaris).
4. Rulu kalkulon (funkcipunkto), poste provu transiran simuladon/scenarojn/balaon.

Pli da ekzemploj: [`examples/README.eo.md`](examples/README.eo.md).

## MCP-integriĝo (laŭvola)

Voltaris inkluzivas lokan MCP-servilon por agentaj iloj (ekz. Claude Code), kiu laboras sur la **sama malfermita projekta stato** kiel la labortabla fenestro.

- Funkcias loke ĉe `127.0.0.1` (nur localhost).
- Protektita per bearer-tokeno.
- Alir-reĝimoj: `ReadOnly`, `ReadCalculate`, `Edit`.
- Dosiera malfermo/konservo povas esti limigita al agordita projekta dosierujo.
- Ŝaltu/agordu ĝin en la aplikaĵaj agordoj (MCP-sekcio).

Por konekti agenton (Claude Code): malfermu **Settings -> MCP**, ŝaltu la servilon kaj kopiu la generitan komandon montratan tie (ĝi jam enhavas la lokan URL kaj token).

## Stato kaj limigoj (v0.1)

Voltaris estas frua labortabla eldono (Tauri 2 + Rust-kerno + React-UI), versio **0.1.0**.

- Dosierformatoj kaj internaj interfacoj povas ŝanĝiĝi antaŭ `1.0`.
- Konstruoj povas esti nesubskribitaj (OS-avertoj estas atendeblaj).
- ngspice estas laŭvola; la enkonstruita solvilo estas uzata defaŭlte.
- La modelo estas blok-nivela/sistem-nivela (ne detala SPICE-modelado de komponantoj).
- Grandaj modeloj estas subtenataj, sed rendimento dependas de projekta grandeco kaj elektita analizo.

## Konstruado el fontkodo

### Postuloj

- **Rust** 1.90+ ([rustup](https://rustup.rs))
- **Tauri 2 sistemaj bibliotekoj** por via platformo: [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
- **Unu JS-ilĉeno** por konstrui la UI: Deno 2 (rekomendita), aŭ Node.js + npm, aŭ Bun
- **ngspice** (laŭvola, por motora komparo/testoj kun ngspice)

Pakoj por Debian/Ubuntu:

```sh
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev \
    libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev
```

### Ruli (dev)

```sh
git clone https://github.com/zvladimir/Voltaris.git
cd Voltaris
cargo run
```

Dum la unua konstruo, `src-tauri/build.rs` konstruas `ui/` per la unua disponebla ilo (`deno`, `npm`, aŭ `bun`) kaj enigas la rezulton.
Se JS-ilĉeno ne estas instalita, la aplikaĵo ankoraŭ povas esti konstruita el la enrepozitigita `ui/dist`.

### Eldona konstruo

```sh
cargo build --release          # binara dosiero: target/release/voltaris
npm run tauri build            # instaliloj per Tauri CLI (package.json)
```

## Testoj kaj kontroloj

La samaj komandoj kiel en CI:

```sh
# Rust
VOLTARIS_SKIP_FRONTEND=1 cargo fmt --all --check
VOLTARIS_SKIP_FRONTEND=1 cargo clippy --workspace --all-targets -- -D warnings
VOLTARIS_SKIP_FRONTEND=1 cargo test --workspace

# UI (Deno 2)
deno install --frozen
deno task typecheck
deno task test
deno task build
```

`VOLTARIS_SKIP_FRONTEND=1` malŝaltas rekonstruon de UI dum Rust-konstruoj.
En Windows PowerShell: `$env:VOLTARIS_SKIP_FRONTEND = "1"`.

## Projekta strukturo

```text
crates/      Rust workspace-crates (modelo, solvila integriĝo, engine, analizo, MCP, ...)
src-tauri/   Labortabla aplikaĵo (Tauri-komandoj/fenestro/konstru-skripto)
ui/          React + TypeScript frontend
examples/    Ekzemplaj .voltaris-projektoj
```

## Crates (por programistoj)

| Crate | Celo |
| --- | --- |
| `voltaris-model` | Projekta modelo: blokoj, pordoj, dratoj, formuloj |
| `voltaris-solver` | Memstara cirkvita solvilo (aparta deponejo): [zvladimir/voltaris-solver](https://github.com/zvladimir/voltaris-solver) |
| `voltaris-circuit` | Projekto -> cirkvita traduko |
| `voltaris-ngspice` | Laŭvola ngspice-backend (netlist/procezo/eliga analizo) |
| `voltaris-engine` | Kalkula tavolo: rezultoj, kontroloj, motora elekto, sweeps/runs |
| `voltaris-analysis` | Analizo de malfortaj lokoj |
| `voltaris-jobs`, `voltaris-worker` | Task-administrilo kaj worker-procezoj |
| `voltaris-project` | Projektdosiera formato (RON) kaj migradoj |
| `voltaris-library` | Komponanta biblioteko |
| `voltaris-core` | Aplikaĵa fasado uzata de UI/MCP/Tauri |
| `voltaris-mcp` | MCP-servilo por agentaj iloj super la malfermita projekto |
| `voltaris-bench` | Benĉmarkoj kaj ekzemploj |

`voltaris-solver` estas pinglita git-dependeco (vidu `[workspace.dependencies]` en `Cargo.toml`), do freŝa klono ne bezonas najbaran dosierujon.

## Kontribuado

Issues kaj pull requests estas bonvenaj.

- Cimoj/ideoj: [GitHub Issues](https://github.com/zvladimir/Voltaris/issues)
- Kontribua gvidilo: [CONTRIBUTING.eo.md](CONTRIBUTING.eo.md)
- Ŝanĝprotokolo: [CHANGELOG.md](CHANGELOG.md)

## Sekureco

Se vi trovas sekurecan problemon (inkluzive MCP/loka-servila), vidu [SECURITY.md](SECURITY.md).

## Permesilo

Permesita sub la **MIT-permesilo**. Vidu [LICENSE](LICENSE).
