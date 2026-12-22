// Impostazioni scelte nella finestra Opzioni.
// File: %LOCALAPPDATA%\FolderExplorer\impostazioni.txt  (righe "chiave=valore")

use std::fs;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

#[derive(Clone)]
pub struct Impostazioni {
    /// indice in temi::TEMI
    pub tema: usize,
    /// trasparenza dello sfondo, 0 = pieno, 100 = invisibile
    pub trasparenza: u32,
    /// sfondo sfocato come i menu di Windows 11
    pub acrilico: bool,
    /// tasto o combinazione da tenere premuti (codici dei tasti, uno per byte)
    pub tasto: u32,
    /// testi in inglese
    pub inglese: bool,
    /// grandezza di nodi e scritte, in percento (70-150)
    pub scala: u32,
    /// i nodi si muovono piano
    pub galleggia: bool,
    /// tipo di animazione (indice in diagramma::ANIMAZIONI)
    pub animazione: usize,
    /// velocità delle animazioni: 0 lenta, 1 normale, 2 veloce
    pub velocita: usize,
    /// cartelle con la stessa iniziale intorno al centro (0-10)
    pub intorno: usize,
    /// sottocartelle mostrate a ogni clic
    pub per_clic: usize,
    /// la mappa si chiude dopo aver aperto una cartella
    pub chiudi_dopo: bool,
    /// cartelle da non mostrare: pezzi di percorso separati da ";"
    pub escludi: String,
    /// dischi e cartelle da mappare: percorsi separati da ";", "*" = tutti i dischi
    pub dischi: String,
    /// false = primo avvio: si apre la finestra di Benvenuto
    pub configurato: bool,
}

impl Default for Impostazioni {
    fn default() -> Self {
        Impostazioni {
            tema: 0,
            trasparenza: 10,
            acrilico: false,
            tasto: 0x14,
            inglese: crate::testi::windows_in_inglese(),
            scala: 100,
            galleggia: true,
            animazione: 0,
            velocita: 1,
            intorno: 5,
            per_clic: 20,
            chiudi_dopo: true,
            escludi: "$Recycle.Bin; System Volume Information".into(),
            dischi: "*".into(),
            configurato: false,
        }
    }
}

impl Impostazioni {
    /// true se il disco ("C:\\" o "C") va mappato.
    /// Dischi e cartelle da mappare (ognuna con le sottocartelle).
    pub fn radici(&self) -> Vec<String> {
        crate::albero::radici(&self.dischi)
    }

    /// Pezzi di percorso esclusi, in minuscolo.
    pub fn esclusi(&self) -> Vec<String> {
        self.escludi.split(';').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect()
    }
}

/// Impostazioni attuali, lette da tutti i thread (finestre, mappatura in sottofondo)
static ATTUALI: LazyLock<Mutex<Impostazioni>> = LazyLock::new(|| Mutex::new(carica()));

fn file() -> PathBuf {
    crate::cartella_dati().join("impostazioni.txt")
}

fn si(v: &str) -> bool {
    v.trim() == "si"
}

fn carica() -> Impostazioni {
    let mut i = Impostazioni::default();
    let Ok(testo) = fs::read_to_string(file()) else { return i };
    i.configurato = true; // il file c'è: non è il primo avvio
    for riga in testo.lines() {
        let Some((k, v)) = riga.split_once('=') else { continue };
        let n = |predefinito: u32| v.trim().parse().unwrap_or(predefinito);
        match k.trim() {
            "tema" => i.tema = (n(0) as usize).min(crate::temi::TEMI.len() - 1),
            "trasparenza" => i.trasparenza = n(10).min(100),
            "acrilico" => i.acrilico = si(v),
            "tasto" => {
                let c = n(0x14);
                if crate::tasti::controlla(c).is_ok() {
                    i.tasto = c;
                }
            }
            "lingua" => i.inglese = v.trim() == "en",
            "scala" => i.scala = n(100).clamp(70, 150),
            "galleggia" => i.galleggia = si(v),
            "animazione" => i.animazione = (n(0) as usize).min(crate::diagramma::ANIMAZIONI.len() - 1),
            "velocita" => i.velocita = (n(1) as usize).min(2),
            "intorno" => i.intorno = (n(5) as usize).min(10),
            "per_clic" => i.per_clic = (n(20) as usize).clamp(5, 200),
            "chiudi_dopo" => i.chiudi_dopo = si(v),
            "escludi" => i.escludi = v.trim().to_string(),
            "dischi" => i.dischi = v.trim().to_string(),
            "configurato" => i.configurato = si(v),
            _ => {}
        }
    }
    i
}

pub fn leggi() -> Impostazioni {
    ATTUALI.lock().unwrap().clone()
}

/// Cambia le impostazioni e le salva subito.
pub fn cambia(f: impl FnOnce(&mut Impostazioni)) {
    {
        let mut a = ATTUALI.lock().unwrap();
        f(&mut a);
        let sn = |b: bool| if b { "si" } else { "no" };
        let testo = format!(
            "tema={}\ntrasparenza={}\nacrilico={}\ntasto={}\nlingua={}\nscala={}\ngalleggia={}\nanimazione={}\nvelocita={}\nintorno={}\nper_clic={}\nchiudi_dopo={}\nescludi={}\ndischi={}\nconfigurato={}\n",
            a.tema,
            a.trasparenza,
            sn(a.acrilico),
            a.tasto,
            if a.inglese { "en" } else { "it" },
            a.scala,
            sn(a.galleggia),
            a.animazione,
            a.velocita,
            a.intorno,
            a.per_clic,
            sn(a.chiudi_dopo),
            a.escludi,
            a.dischi,
            sn(a.configurato)
        );
        let _ = fs::write(file(), testo);
    }
}
