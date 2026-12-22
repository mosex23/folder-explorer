# Folder Explorer

**Open any folder in a second.** Hold <kbd>Caps Lock</kbd>, press a letter, and your most used folders starting with that letter appear as a living node graph. Click to explore, double-click to open.

*[Italiano più sotto](#italiano)* · [Presentation page](docs/index.html)

![Folder Explorer — Neon theme](docs/img/neon.png)

## Why

File Explorer is great for browsing, slow for *going back* to the places you use every day. Folder Explorer learns which folders you open and puts them one keystroke away:

- hold <kbd>Caps Lock</kbd> + <kbd>P</kbd> → **Projects** in the centre, the other folders starting with *P* around it, the path it lives in on one side;
- click a node → its subfolders fly out of it, click again → they go back;
- double-click → the folder opens in File Explorer;
- release <kbd>Caps Lock</kbd> → the map disappears.

## Features

- **Learns from you**: counts the folders you open in File Explorer and ranks them by use, then by last use, then by depth. Works from the first minute: with no history, shallower folders come first.
- **Your drives, your choice**: maps every folder of the local and network drives you tick, in the background (16 threads, links and junctions skipped) and refreshes the map once a day.
- **Node graph**: nodes repel each other, links act as springs, everything floats gently. Drag a node to move it; hover to highlight its connections.
- **10 themes**: Neon, Paper, Terminal, Ocean, Nord, Sakura, Ember, Forest, Cyberpunk, Black & white.
- **Background**: adjustable transparency, or Windows 11 style *acrylic* blur.
- **5 animations** (Bounce, Smooth, Elastic, Fade, None) at 3 speeds.
- **Your key**: any key or combination (Caps Lock, AltGr, F13, Ctrl + Alt…): type it or press **● Record** and hit it.
- **Tray icon** with Options, About and Quit; optional start with Windows.
- **Italian and English** interface (follows Windows by default).
- **Private**: everything stays on your PC, no network access, no telemetry.
- **Small and fast**: a single native `.exe` (Rust + Direct2D), ~300 000 folders load in about 150 ms.

| Cyberpunk | Sakura |
|---|---|
| ![Cyberpunk theme](docs/img/cyberpunk.png) | ![Sakura theme](docs/img/sakura.png) |

## Install

1. Download `folder_explorer.exe` from the [Releases](../../releases) page.
2. Run it. An icon appears next to the clock and a **Welcome** window opens.
3. Choose language, key, theme, **Start with Windows** and the drives or folders to map (local and network), then press **Start**.
4. The drives are read in the background: a large disk takes from a few seconds to a couple of minutes, a network drive longer. While it works, the icon next to the clock becomes a ring that fills up (hover it to see the drive and the percentage). A notification says when the map is ready.

Everything can be changed later: right-click the icon → **Options**.

Requirements: Windows 10 or 11, 64 bit.

> Folder Explorer listens to the keyboard (a low-level hook) to catch the key combination, so some antivirus programs may ask for confirmation. The source code is all here.

## Use

| Action | What happens |
|---|---|
| Hold the key + a letter | the map of the folders starting with that letter appears |
| Another letter (still holding) | the map changes letter |
| Click a node | its subfolders come out (max 20, then a "+N more" node); click again to close them |
| Double-click a node | the folder opens in File Explorer |
| Drag a node | moves it; it stays where you drop it |
| Release the key | the map closes |
| <kbd>Shift</kbd> + <kbd>Caps Lock</kbd> | normal Caps Lock |

## Options

![Options window](docs/img/options.png)

| Appearance | Behaviour |
|---|---|
| Theme (10) | Key or combination to hold down (type it or ● Record) |
| Background transparency 0–100 % | Language |
| Acrylic background | Folders around the centre (0–10) |
| Size of nodes and text 70–150 % | Subfolders shown per click |
| Animation type and speed | Close the map after opening a folder |
| Gently floating nodes | Start with Windows |
| | Rebuild the map now · Initial setup… |
| **Drives and folders to map** (tree like File Explorer, tick a whole drive or single folders) | Hide folders whose path contains… |

Settings are saved in `%LOCALAPPDATA%\FolderExplorer\impostazioni.txt`.

## How it works

| File in `%LOCALAPPDATA%\FolderExplorer\` | Content |
|---|---|
| `mappa_C.txt`, `mappa_D.txt`, … | every folder of that drive, one per line |
| `uso.txt` | `count <TAB> last use (unix) <TAB> path` for each folder you opened |
| `impostazioni.txt` | your options |

- **Usage**: every 1.5 s the program reads the folders open in File Explorer windows and tabs (`IShellWindows`) and adds one when a new one appears. Only folders inside the chosen drives and folders are recorded, and only after you press **Start** in the Welcome window. Everything stays on your PC; **Options → Clear history** empties `uso.txt`.
- **Search**: folders are indexed by the first letter of their name; ranking is opens → last use → depth → path length.
- **Graph**: Win32 window with per-pixel transparency (DWM) drawn with Direct2D/DirectWrite at about 60 fps.

### Command line (for testing)

```
folder_explorer scan C:\ D:\    rebuild the map of these drives now
folder_explorer top PDM         print centre + others for each letter
folder_explorer watch           print the folders as you open them
folder_explorer keys            test the key combination in the terminal
```

## Build from source

```
git clone https://github.com/mosex23/folder-explorer.git
cd folder-explorer
cargo build --release
```

Needs Rust 1.85 or newer (edition 2024) with the MSVC toolchain. The executable is `target\release\folder_explorer.exe`. Only one dependency: [`windows`](https://crates.io/crates/windows) by Microsoft.

The source code comments are in Italian.

Releases are built automatically by GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)): push a tag like `v0.1.2` that matches the version in `Cargo.toml` and the exe appears on the Releases page.

## License

[MIT](LICENSE)

---

<a id="italiano"></a>

# Folder Explorer (italiano)

**Apri qualsiasi cartella in un secondo.** Tieni premuto <kbd>Bloc Maiusc</kbd>, premi una lettera: le cartelle che usi di più con quell'iniziale compaiono come una mappa di nodi che si muove. Clic per esplorare, doppio clic per aprire.

## Perché

Esplora risorse va benissimo per cercare, è lento per *tornare* nei posti che usi ogni giorno. Folder Explorer impara quali cartelle apri e le mette a un tasto di distanza:

- <kbd>Bloc Maiusc</kbd> + <kbd>P</kbd> → **Progetti** al centro, intorno le altre cartelle che iniziano per *P*, da un lato il percorso in cui si trova;
- clic su un nodo → le sue sottocartelle escono da lui, altro clic → rientrano;
- doppio clic → la cartella si apre in Esplora risorse;
- lasci <kbd>Bloc Maiusc</kbd> → la mappa sparisce.

## Cosa fa

- **Impara da te**: conta le cartelle che apri in Esplora risorse e le ordina per uso, poi per ultimo uso, poi per profondità. Funziona da subito: senza storia vengono prima le cartelle meno profonde.
- **I dischi che scegli**: mappa in sottofondo tutte le cartelle dei dischi locali e di rete spuntati (16 thread, salta link e junction) e rinfresca la mappa una volta al giorno.
- **Mappa a nodi**: i nodi si respingono, le linee fanno da molle, tutto galleggia piano. Trascina un nodo per spostarlo; passa col mouse per illuminare i suoi collegamenti.
- **10 temi**: Neon, Carta, Terminale, Oceano, Nord, Sakura, Brace, Bosco, Cyberpunk, Bianco e nero.
- **Sfondo**: trasparenza regolabile, oppure sfocatura *acrilica* come Windows 11.
- **5 animazioni** (Rimbalzo, Morbida, Elastica, Dissolvenza, Nessuna) a 3 velocità.
- **Il tuo tasto**: qualsiasi tasto o combinazione (Bloc Maiusc, AltGr, F13, Ctrl + Alt…): scrivilo o premi **● Registra** e poi il tasto.
- **Icona vicino all'orologio** con Opzioni, Info e Chiudi; avvio con Windows a scelta.
- **Italiano e inglese** (di serie segue la lingua di Windows).
- **Privato**: tutto resta sul tuo PC, nessun accesso a internet, nessuna raccolta dati.
- **Piccolo e veloce**: un solo `.exe` nativo (Rust + Direct2D), circa 300 000 cartelle caricate in 150 ms.

## Installazione

1. Scarica `folder_explorer.exe` dalla pagina [Releases](../../releases).
2. Avvialo: compare un'icona vicino all'orologio e si apre la finestra di **Benvenuto**.
3. Scegli lingua, tasto, tema, **Avvia con Windows** e i dischi o le cartelle da mappare (locali e di rete), poi premi **Inizia**.
4. I dischi si leggono in sottofondo: da pochi secondi a un paio di minuti per un disco grande, di più per un disco di rete. Intanto l'icona vicino all'orologio diventa un anello che si riempie (passaci sopra col mouse per vedere il disco e la percentuale). Un avviso dice quando la mappa è pronta.

Tutto si cambia dopo: tasto destro sull'icona → **Opzioni**.

Serve Windows 10 o 11 a 64 bit.

> Folder Explorer ascolta la tastiera (un "gancio" di basso livello) per riconoscere la combinazione di tasti, quindi qualche antivirus potrebbe chiedere conferma. Il codice sorgente è tutto qui.

## Uso

| Azione | Cosa succede |
|---|---|
| Tasto tenuto + una lettera | compare la mappa delle cartelle con quell'iniziale |
| Un'altra lettera (sempre tenendo) | la mappa cambia lettera |
| Clic su un nodo | escono le sue sottocartelle (al massimo 20, poi un nodo "+N altre"); altro clic per richiuderle |
| Doppio clic su un nodo | la cartella si apre in Esplora risorse |
| Trascina un nodo | lo sposti; resta dove lo lasci |
| Lasci il tasto | la mappa si chiude |
| <kbd>Shift</kbd> + <kbd>Bloc Maiusc</kbd> | maiuscolo normale |

## Opzioni

| Aspetto | Comportamento |
|---|---|
| Tema (10) | Tasto o combinazione da tenere premuti (scritti o con ● Registra) |
| Trasparenza dello sfondo 0–100 % | Lingua |
| Sfondo acrilico | Cartelle intorno al centro (0–10) |
| Grandezza di nodi e scritte 70–150 % | Sottocartelle mostrate a ogni clic |
| Tipo e velocità delle animazioni | Chiudi la mappa dopo aver aperto una cartella |
| Nodi che galleggiano piano | Avvia con Windows |
| | Rifai la mappa adesso · Configurazione iniziale… |
| **Dischi e cartelle da mappare** (albero come in Esplora risorse: un disco intero o singole cartelle) | Non mostrare le cartelle il cui percorso contiene… |

Le impostazioni stanno in `%LOCALAPPDATA%\FolderExplorer\impostazioni.txt`.

## Come funziona

- **Mappa**: un file per disco (`mappa_C.txt`, …) con tutte le cartelle, una per riga.
- **Uso**: ogni 1,5 s il programma legge le cartelle aperte nelle finestre e schede di Esplora risorse (`IShellWindows`) e conta +1 quando ne compare una nuova (`uso.txt`). Si ricordano solo le cartelle dentro i dischi e le cartelle scelti, e solo dopo aver premuto **Inizia** nel Benvenuto. Resta tutto sul PC; **Opzioni → Cancella la cronologia** svuota `uso.txt`.
- **Ricerca**: cartelle indicizzate per iniziale del nome; ordine = aperture → ultimo uso → profondità → lunghezza del percorso.
- **Grafica**: finestra Win32 con trasparenza per pixel (DWM), disegnata con Direct2D/DirectWrite a circa 60 fotogrammi al secondo.

## Compilare

```
git clone https://github.com/mosex23/folder-explorer.git
cd folder-explorer
cargo build --release
```

Serve Rust 1.85 o più recente (edizione 2024) con la toolchain MSVC. L'eseguibile è `target\release\folder_explorer.exe`. Una sola dipendenza: [`windows`](https://crates.io/crates/windows) di Microsoft.

Le Release le crea da sola GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)): basta caricare un tag come `v0.1.2`, uguale alla versione in `Cargo.toml`, e l'exe compare nella pagina Releases.

## Licenza

[MIT](LICENSE)
