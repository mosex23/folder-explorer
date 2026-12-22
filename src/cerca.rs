// Ricerca per lettera: tutte le cartelle mappate, divise per iniziale del nome,
// ordinate per uso (aperture, poi ultimo uso) e, a parità, per profondità (meno profonde prima).

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs;

use crate::uso::Registro;

pub struct Indice {
    cartelle: Vec<String>,
    per_lettera: HashMap<char, Vec<u32>>,
}

/// Nome della cartella (ultimo pezzo del percorso).
pub fn nome(p: &str) -> &str {
    p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(p)
}

fn iniziale(p: &str) -> Option<char> {
    nome(p).chars().next()?.to_lowercase().next()
}

/// true se il percorso è su un disco fisso (lì controllare se esiste è veloce).
fn su_disco_locale(p: &str) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
    let Some(radice) = p.get(..3).filter(|r| r.ends_with(":\\")) else { return false };
    unsafe { GetDriveTypeW(&windows::core::HSTRING::from(radice)) == DRIVE_FIXED }
}

fn profondita(p: &str) -> usize {
    p.trim_end_matches('\\').matches('\\').count()
}

/// Carica tutte le mappe (mappa_*.txt) più le cartelle del registro d'uso non ancora mappate.
pub fn carica(registro: &Registro) -> Indice {
    let mut cartelle = Vec::new();
    // solo le mappe dei dischi e delle cartelle scelti nelle impostazioni
    for radice in crate::impostazioni::leggi().radici() {
        if let Ok(t) = fs::read_to_string(crate::scan::file_mappa(&radice)) {
            cartelle.extend(t.lines().map(str::to_string));
        }
    }
    // cartelle aperte ma non ancora nelle mappe (es. create oggi): solo dentro i dischi
    // e le cartelle scelti, e su un disco locale solo se esistono ancora
    let imp = crate::impostazioni::leggi();
    let tutti = imp.dischi.trim() == "*";
    let radici: Vec<String> = imp.radici().iter().map(|r| r.trim_end_matches('\\').to_lowercase()).collect();
    let note: HashSet<String> = cartelle.iter().map(|c| c.to_lowercase()).collect();
    for (chiave, voce) in registro {
        if note.contains(chiave) {
            continue;
        }
        let dentro = radici.iter().any(|r| chiave == r || chiave.starts_with(&format!("{r}\\")));
        let di_rete = chiave.starts_with("\\\\");
        if !(dentro || (tutti && di_rete)) {
            continue;
        }
        if su_disco_locale(chiave) && !std::path::Path::new(&voce.percorso).exists() {
            continue; // cancellata o rinominata
        }
        cartelle.push(voce.percorso.clone());
    }

    let mut per_lettera: HashMap<char, Vec<u32>> = HashMap::new();
    for (i, c) in cartelle.iter().enumerate() {
        if let Some(l) = iniziale(c) {
            per_lettera.entry(l).or_default().push(i as u32);
        }
    }
    Indice { cartelle, per_lettera }
}

impl Indice {
    pub fn totale(&self) -> usize {
        self.cartelle.len()
    }

    /// Le `n` cartelle migliori con quella iniziale: la prima è quella da mettere al centro.
    /// `esclusi`: pezzi di percorso in minuscolo da saltare.
    pub fn cerca<'a>(&'a self, registro: &Registro, lettera: char, n: usize, esclusi: &[String]) -> Vec<(&'a str, u64)> {
        let l = lettera.to_lowercase().next().unwrap_or(lettera);
        let Some(idx) = self.per_lettera.get(&l) else { return Vec::new() };

        let mut candidati: Vec<(&str, u64, u64)> = idx
            .iter()
            .map(|&i| self.cartelle[i as usize].as_str())
            .filter(|p| esclusi.is_empty() || !esclusi.iter().any(|e| p.to_lowercase().contains(e.as_str())))
            .map(|p| {
                let (conteggio, ultimo) = registro
                    .get(&p.to_lowercase())
                    .map(|v| (v.conteggio, v.ultimo))
                    .unwrap_or((0, 0));
                (p, conteggio, ultimo)
            })
            .collect();

        candidati.sort_by_key(|&(p, c, u)| (Reverse(c), Reverse(u), profondita(p), p.len()));
        candidati.truncate(n);
        candidati.into_iter().map(|(p, c, _)| (p, c)).collect()
    }
}
