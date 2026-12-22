// Ricerca per lettera: tutte le cartelle mappate, divise per iniziale del nome,
// ordinate per uso (aperture, poi ultimo uso) e, a parità, per profondità (meno profonde prima).

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use crate::uso::Registro;

pub struct Indice {
    cartelle: Vec<String>,
    /// le stesse in minuscolo, per non metterne una due volte
    note: HashSet<String>,
    per_lettera: HashMap<char, Vec<u32>>,
    /// la scelta dei dischi con cui è stato fatto
    selezione: Selezione,
}

/// Dischi e cartelle scelti nelle impostazioni, pronti per i confronti.
#[derive(Clone)]
pub struct Selezione {
    /// radici in minuscolo, senza "\" finale
    radici: Vec<String>,
    /// "*" = tutti i dischi: valgono anche le cartelle di rete aperte con \\server\...
    tutti: bool,
}

impl Selezione {
    pub fn attuale() -> Selezione {
        let imp = crate::impostazioni::leggi();
        Selezione {
            radici: imp.radici().iter().map(|r| r.trim_end_matches('\\').to_lowercase()).collect(),
            tutti: imp.dischi.trim() == "*",
        }
    }

    /// true se il percorso (in minuscolo) sta dentro i dischi e le cartelle scelti.
    pub fn contiene(&self, chiave: &str) -> bool {
        let chiave = chiave.trim_end_matches('\\');
        let dentro = self.radici.iter().any(|r| chiave == r || chiave.starts_with(&format!("{r}\\")));
        dentro || (self.tutti && chiave.starts_with("\\\\"))
    }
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

/// false solo se la cartella è su un disco fisso e non c'è più (cancellata o rinominata).
/// Sui dischi di rete non si controlla: con un NAS lento bloccherebbe la mappa.
pub fn ancora_li(p: &str) -> bool {
    !su_disco_locale(p) || std::path::Path::new(p).is_dir()
}

fn profondita(p: &str) -> usize {
    p.trim_end_matches('\\').matches('\\').count()
}

/// Carica le mappe dei dischi e delle cartelle scelti, più le cartelle del registro d'uso non ancora mappate.
pub fn carica(registro: &Registro) -> Indice {
    let mut indice = Indice {
        cartelle: Vec::new(),
        note: HashSet::new(),
        per_lettera: HashMap::new(),
        selezione: Selezione::attuale(),
    };
    for radice in crate::impostazioni::leggi().radici() {
        // una mappa che non è di questa radice (o non c'è) si salta
        for c in crate::scan::leggi_mappa(&radice).unwrap_or_default() {
            indice.metti(c);
        }
    }
    indice.aggiungi_registro(registro);
    indice
}

impl Indice {
    pub fn totale(&self) -> usize {
        self.cartelle.len()
    }

    /// Aggiunge una cartella, se non c'è già (anche quando due radici scelte si sovrappongono).
    fn metti(&mut self, c: String) {
        if !self.note.insert(c.to_lowercase()) {
            return;
        }
        if let Some(l) = iniziale(&c) {
            self.per_lettera.entry(l).or_default().push(self.cartelle.len() as u32);
        }
        self.cartelle.push(c);
    }

    /// Cartelle aperte ma non ancora nelle mappe (es. create oggi): solo dentro i dischi e le
    /// cartelle scelti, e su un disco locale solo se esistono ancora. Si chiama anche a ogni lettera,
    /// così una cartella nuova si trova subito, senza aspettare la mappa del giorno dopo.
    pub fn aggiungi_registro(&mut self, registro: &Registro) {
        let nuove: Vec<String> = registro
            .iter()
            .filter(|(chiave, _)| !self.note.contains(*chiave) && self.selezione.contiene(chiave))
            .filter(|(_, voce)| ancora_li(&voce.percorso))
            .map(|(_, voce)| voce.percorso.clone())
            .collect();
        for c in nuove {
            self.metti(c);
        }
    }

    /// Le `n` cartelle migliori il cui nome comincia con `prefisso` (senza distinguere maiuscole).
    /// `esclusi`: pezzi di percorso in minuscolo da saltare. Le cartelle sparite da un disco
    /// locale dopo l'ultima mappa si saltano.
    pub fn cerca<'a>(&'a self, registro: &Registro, prefisso: &str, n: usize, esclusi: &[String]) -> Vec<(&'a str, u64)> {
        let prefisso = prefisso.to_lowercase();
        let Some(l) = prefisso.chars().next() else { return Vec::new() };
        let Some(idx) = self.per_lettera.get(&l) else { return Vec::new() };

        let mut candidati: Vec<(&str, u64, u64)> = idx
            .iter()
            .map(|&i| self.cartelle[i as usize].as_str())
            .filter(|p| comincia_con(p, &prefisso))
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
        candidati.into_iter().filter(|(p, _, _)| ancora_li(p)).take(n).map(|(p, c, _)| (p, c)).collect()
    }
}

/// true se il nome della cartella comincia con `prefisso` (già in minuscolo).
pub fn comincia_con(p: &str, prefisso: &str) -> bool {
    nome(p).to_lowercase().starts_with(prefisso)
}

#[cfg(test)]
mod prove {
    use super::{Selezione, comincia_con};

    #[test]
    fn prefissi() {
        assert!(comincia_con(r"C:\Lavoro\Progetti", "pro"));
        assert!(comincia_con(r"C:\Lavoro\Progetti", "p"));
        assert!(!comincia_con(r"C:\Lavoro\Progetti", "pra"));
        assert!(comincia_con(r"C:\Città", "città"));
    }

    #[test]
    fn dentro_la_selezione() {
        let s = Selezione { radici: vec![r"c:\lavoro".into(), r"d:".into()], tutti: false };
        assert!(s.contiene(r"c:\lavoro"));
        assert!(s.contiene(r"c:\lavoro\a"));
        assert!(!s.contiene(r"c:\lavoro2"));
        assert!(s.contiene(r"d:\"));
        assert!(s.contiene(r"d:\x"));
        assert!(!s.contiene(r"\\nas\foto"));
        let tutti = Selezione { radici: vec![], tutti: true };
        assert!(tutti.contiene(r"\\nas\foto"));
    }
}

#[cfg(test)]
mod prove_cartelle_sparite {
    #[test]
    fn cartella_rinominata_non_si_propone() {
        let base = std::env::temp_dir().join(format!("fe_prova_cerca_{}", std::process::id()));
        let zeta = base.join("Zeta");
        std::fs::create_dir_all(&zeta).unwrap();
        let p = zeta.to_string_lossy().into_owned();
        assert!(super::ancora_li(&p));
        std::fs::rename(&zeta, base.join("Beta")).unwrap();
        assert!(!super::ancora_li(&p));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
