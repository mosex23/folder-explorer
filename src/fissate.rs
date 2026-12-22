// Cartelle fissate con il tasto destro sulla mappa: compaiono sempre per prime
// quando si scrive l'inizio del loro nome.
// File: %LOCALAPPDATA%\FolderExplorer\fissate.txt  (un percorso per riga)

use std::path::PathBuf;

fn file() -> PathBuf {
    crate::cartella_dati().join("fissate.txt")
}

pub fn carica() -> Vec<String> {
    std::fs::read_to_string(file())
        .map(|t| t.lines().map(str::trim).filter(|r| crate::albero::assoluto(r)).map(str::to_string).collect())
        .unwrap_or_default()
}

/// Fissa la cartella o la toglie dalle fissate. Restituisce true se ora è fissata.
pub fn cambia(percorso: &str) -> bool {
    let mut v = carica();
    let prima = v.len();
    let chiave = percorso.to_lowercase();
    v.retain(|p| p.to_lowercase() != chiave);
    let fissata = v.len() == prima;
    if fissata {
        v.push(percorso.to_string());
    }
    let testo: String = v.iter().map(|p| format!("{p}\n")).collect();
    if let Err(e) = crate::impostazioni::scrivi_sicuro(&file(), &testo) {
        crate::vassoio::fumetto(crate::testi::t("Cartella non fissata", "Folder not pinned"), &e.to_string());
    }
    fissata
}
