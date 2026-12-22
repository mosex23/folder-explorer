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
    /// grandezza dei nodi, in percento (70-200)
    pub scala: u32,
    /// grandezza delle scritte, in percento (70-150)
    pub scala_testo: u32,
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
    /// dischi e cartelle da mappare: percorsi separati da "|", "*" = tutti i dischi
    pub dischi: String,
    /// false = primo avvio: si apre la finestra di Benvenuto
    pub configurato: bool,
    /// una volta al giorno chiede a GitHub se c'è una versione nuova
    pub versioni: bool,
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
            scala_testo: 100,
            galleggia: true,
            animazione: 0,
            velocita: 1,
            intorno: 6,
            per_clic: 20,
            chiudi_dopo: true,
            escludi: "$Recycle.Bin; System Volume Information".into(),
            dischi: "*".into(),
            configurato: false,
            versioni: true,
        }
    }
}

impl Impostazioni {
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
    match fs::read_to_string(file()) {
        Ok(testo) => da_testo(&testo),
        Err(_) => Impostazioni::default(),
    }
}

/// Legge il file delle impostazioni. È "configurato" solo se il file dice "configurato=si"
/// e contiene la scelta dei dischi: un file vuoto, troncato o con una scelta poco chiara
/// riapre il Benvenuto e intanto non si legge nessun disco.
pub fn da_testo(testo: &str) -> Impostazioni {
    let mut i = Impostazioni::default();
    let (mut confermato, mut nuova, mut vecchia, mut dubbia) = (false, None, None, false);
    let mut testo_scala = None;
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
            "scala" => i.scala = n(100).clamp(70, 200),
            "scala_testo" => testo_scala = Some(n(100).clamp(70, 150)),
            "galleggia" => i.galleggia = si(v),
            "animazione" => i.animazione = (n(0) as usize).min(crate::diagramma::ANIMAZIONI.len() - 1),
            "velocita" => i.velocita = (n(1) as usize).min(2),
            "intorno" => i.intorno = (n(5) as usize).min(10),
            "per_clic" => i.per_clic = (n(20) as usize).clamp(5, 200),
            "chiudi_dopo" => i.chiudi_dopo = si(v),
            "escludi" => i.escludi = v.trim().to_string(),
            // formato attuale: "*" o percorsi separati da "|"
            "radici" => nuova = Some(v.trim().to_string()),
            // formato delle versioni 0.1.x
            "dischi" => {
                let (s, d) = crate::albero::da_vecchio_formato(v);
                vecchia = Some(s);
                dubbia = d;
            }
            "configurato" => confermato = si(v),
            "versioni" => i.versioni = si(v),
            _ => {}
        }
    }
    let scelta = match (nuova, vecchia) {
        (Some(s), _) => Some(s),
        (None, Some(s)) => Some(s),
        _ => {
            dubbia = false;
            None
        }
    };
    if let Some(s) = &scelta {
        i.dischi.clone_from(s);
    }
    i.configurato = confermato && scelta.is_some() && !dubbia;
    // fino alla 0.1.4 una sola grandezza valeva per nodi e scritte
    i.scala_testo = testo_scala.unwrap_or(i.scala.min(150));
    i
}

/// Il testo del file delle impostazioni.
pub fn in_testo(a: &Impostazioni) -> String {
    let sn = |b: bool| if b { "si" } else { "no" };
    format!(
        "tema={}\ntrasparenza={}\nacrilico={}\ntasto={}\nlingua={}\nscala={}\nscala_testo={}\ngalleggia={}\nanimazione={}\nvelocita={}\nintorno={}\nper_clic={}\nchiudi_dopo={}\nescludi={}\nradici={}\nconfigurato={}\nversioni={}\n",
        a.tema,
        a.trasparenza,
        sn(a.acrilico),
        a.tasto,
        if a.inglese { "en" } else { "it" },
        a.scala,
        a.scala_testo,
        sn(a.galleggia),
        a.animazione,
        a.velocita,
        a.intorno,
        a.per_clic,
        sn(a.chiudi_dopo),
        a.escludi,
        a.dischi,
        sn(a.configurato),
        sn(a.versioni)
    )
}

/// Scrive su un file temporaneo nella stessa cartella e poi lo mette al posto del vecchio:
/// se qualcosa va storto resta il file di prima, intero.
pub fn scrivi_sicuro(file: &std::path::Path, testo: &str) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = file.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(testo.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, file)
}

pub fn leggi() -> Impostazioni {
    ATTUALI.lock().unwrap().clone()
}

/// Cambia le impostazioni e le salva subito. Se il salvataggio non riesce lo dice con un avviso.
pub fn cambia(f: impl FnOnce(&mut Impostazioni)) -> bool {
    let esito = {
        let mut a = ATTUALI.lock().unwrap();
        f(&mut a);
        scrivi_sicuro(&file(), &in_testo(&a))
    };
    if let Err(e) = &esito {
        crate::vassoio::fumetto(
            crate::testi::t("Impostazioni non salvate", "Settings not saved"),
            &format!("{}: {e}", file().display()),
        );
    }
    esito.is_ok()
}

#[cfg(test)]
mod prove {
    use super::{Impostazioni, da_testo, in_testo, scrivi_sicuro};

    #[test]
    fn file_vuoti_o_troncati_non_attivano_i_dischi() {
        assert!(!da_testo("").configurato);
        assert!(!da_testo("tema=1\ntrasparenza=10\n").configurato); // troncato prima della scelta
        assert!(!da_testo("tema=1\nradici=*\n").configurato); // manca configurato=si
        assert!(!da_testo("dischi=C:\\Documenti;D\nconfigurato=si\n").configurato); // scelta poco chiara
        // scelta vuota ma valida: configurato, nessun disco
        let vuota = da_testo("radici=\nconfigurato=si\n");
        assert!(vuota.configurato);
        assert!(vuota.radici().is_empty());
    }

    #[test]
    fn versioni_vecchie_e_andata_ritorno() {
        let vecchia = da_testo("dischi=C,D\nconfigurato=si\n");
        assert!(vecchia.configurato);
        assert_eq!(vecchia.radici(), vec![r"C:\", r"D:\"]);

        let mut i = Impostazioni::default();
        i.dischi = r"C:\Progetti,2026|C:\Documenti;D".into();
        i.configurato = true;
        let riletto = da_testo(&in_testo(&i));
        assert!(riletto.configurato);
        assert_eq!(riletto.radici(), vec![r"C:\Progetti,2026", r"C:\Documenti;D"]);
    }

    #[test]
    fn salvataggio_fallito_lascia_il_file_di_prima() {
        let d = std::env::temp_dir().join(format!("fe_prova_imp_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("impostazioni.txt");
        std::fs::write(&f, "buono").unwrap();
        // il temporaneo non si può creare (c'è una cartella con quel nome): errore, file intatto
        std::fs::create_dir_all(f.with_extension("tmp")).unwrap();
        assert!(scrivi_sicuro(&f, "nuovo").is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "buono");
        std::fs::remove_dir(f.with_extension("tmp")).unwrap();
        scrivi_sicuro(&f, "nuovo").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "nuovo");
        std::fs::remove_file(&f).unwrap();
        std::fs::remove_dir(&d).unwrap();
    }
}
