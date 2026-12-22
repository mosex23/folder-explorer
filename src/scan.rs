// Mappa di tutte le cartelle di un disco.
// Salva una mappa per disco in %LOCALAPPDATA%\FolderExplorer\mappa_<lettera>.txt

use std::fs;
use std::io::{BufWriter, Write};
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::Instant;

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const THREADS: usize = 16;

struct Coda {
    da_fare: Vec<PathBuf>,
    attivi: usize,
}

struct Risultato {
    cartelle: Vec<String>,
    /// cartelle con accesso negato (normale: cartelle di sistema)
    negate: usize,
    /// cartelle non lette per altri errori (disco o rete che non rispondono)
    guasti: usize,
}

/// Scorre in parallelo tutte le sottocartelle di `radice`.
/// Salta link e junction (evitano giri infiniti, es. "Documents and Settings").
fn scansiona(radice: PathBuf) -> Risultato {
    let coda = Mutex::new(Coda { da_fare: vec![radice], attivi: 0 });
    let segnale = Condvar::new();

    let parziali: Vec<Risultato> = std::thread::scope(|s| {
        let lavori: Vec<_> = (0..THREADS)
            .map(|_| {
                s.spawn(|| {
                    let mut mie = Risultato { cartelle: Vec::new(), negate: 0, guasti: 0 };
                    loop {
                        // prende una cartella dalla coda, o finisce se non c'è più lavoro
                        let dir = {
                            let mut c = coda.lock().unwrap();
                            loop {
                                if let Some(d) = c.da_fare.pop() {
                                    c.attivi += 1;
                                    break Some(d);
                                }
                                if c.attivi == 0 {
                                    break None;
                                }
                                c = segnale.wait(c).unwrap();
                            }
                        };
                        let Some(dir) = dir else {
                            segnale.notify_all();
                            return mie;
                        };

                        let mut trovate = Vec::new();
                        match fs::read_dir(&dir) {
                            Ok(voci) => {
                                for v in voci.flatten() {
                                    let Ok(meta) = v.metadata() else { continue };
                                    if !meta.is_dir()
                                        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
                                    {
                                        continue;
                                    }
                                    let p = v.path();
                                    mie.cartelle.push(p.to_string_lossy().into_owned());
                                    trovate.push(p);
                                }
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => mie.negate += 1,
                            // sparita nel frattempo: non è un guasto
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                            Err(_) => mie.guasti += 1,
                        }

                        // per l'icona di avanzamento vicino all'orologio
                        crate::sfondo::TROVATE.fetch_add(trovate.len(), std::sync::atomic::Ordering::Relaxed);
                        let mut c = coda.lock().unwrap();
                        c.da_fare.extend(trovate);
                        c.attivi -= 1;
                        drop(c);
                        segnale.notify_all();
                    }
                })
            })
            .collect();
        lavori.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut tot = Risultato { cartelle: Vec::new(), negate: 0, guasti: 0 };
    for p in parziali {
        tot.cartelle.extend(p.cartelle);
        tot.negate += p.negate;
        tot.guasti += p.guasti;
    }
    tot.cartelle.sort_unstable();
    tot
}

/// Prima riga di ogni mappa: "#radice<TAB>C:\Lavoro" (un percorso non comincia mai con "#").
pub const INTESTAZIONE: &str = "#radice\t";

/// true per un disco intero ("C:\"), false per una cartella.
fn e_un_disco(radice: &str) -> bool {
    radice.trim_end_matches('\\').len() <= 2
}

/// Impronta del percorso completo (FNV-1a a 64 bit, senza distinguere maiuscole).
fn impronta(testo: &str) -> u64 {
    testo.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// File della mappa: disco intero "C:\" -> mappa_C.txt;
/// una cartella -> mappa_C_Lavoro_Progetti_<impronta>.txt (l'impronta del percorso completo
/// tiene distinte cartelle come "A-B" e "A B"; il nome è accorciato).
pub fn file_mappa(radice: &str) -> PathBuf {
    let senza = radice.trim_end_matches('\\');
    let pulito: String = senza
        .chars()
        .filter(|&c| c != ':')
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .take(40)
        .collect();
    let nome = if e_un_disco(radice) {
        format!("mappa_{}.txt", pulito.to_uppercase())
    } else {
        format!("mappa_{}_{:016x}.txt", pulito.to_uppercase(), impronta(senza))
    };
    crate::cartella_dati().join(nome)
}

/// Le cartelle di una mappa salvata, solo se la mappa è proprio di quella radice.
/// Le mappe dei dischi fatte dalle versioni 0.1.x (senza intestazione) valgono ancora.
pub fn leggi_mappa(radice: &str) -> Option<Vec<String>> {
    let testo = fs::read_to_string(file_mappa(radice)).ok()?;
    let mut righe = testo.lines();
    let prima = righe.next()?;
    let mut cartelle = Vec::new();
    match prima.strip_prefix(INTESTAZIONE) {
        Some(r) if r.trim_end_matches('\\').eq_ignore_ascii_case(radice.trim_end_matches('\\')) => {}
        Some(_) => return None, // mappa di un'altra cartella
        None if e_un_disco(radice) => cartelle.push(prima.to_string()),
        None => return None,
    }
    cartelle.extend(righe.filter(|r| !r.is_empty()).map(str::to_string));
    Some(cartelle)
}

/// Scansiona un disco e salva la mappa. Restituisce (cartelle, secondi, accessi negati).
/// Se la lettura si interrompe per un errore che non sia un "accesso negato" (es. NAS che cade
/// a metà) dà errore e resta l'ultima mappa buona.
pub fn salva_mappa(radice: &str) -> std::io::Result<(usize, f64, usize)> {
    // disco non raggiungibile (es. NAS spento): errore, e resta l'ultima mappa buona
    fs::read_dir(radice)?;
    let inizio = Instant::now();
    let mut r = scansiona(PathBuf::from(radice));
    // qualche cartella strana capita (es. segnaposto del cloud); tante vogliono dire disco o rete caduti
    if r.guasti > 20.max(r.cartelle.len() / 100) {
        return Err(std::io::Error::other(format!("{} cartelle non lette per un errore del disco", r.guasti)));
    }
    // una cartella scelta da sola (non un disco intero) fa parte della sua mappa
    if !e_un_disco(radice) {
        r.cartelle.insert(0, radice.trim_end_matches('\\').to_string());
    }
    let secondi = inizio.elapsed().as_secs_f64();
    // scrive su un file temporaneo e poi lo rinomina, così chi legge non trova mai mezza mappa
    let file = file_mappa(radice);
    let tmp = file.with_extension("tmp");
    let scritto = (|| {
        let mut w = BufWriter::new(fs::File::create(&tmp)?);
        writeln!(w, "{INTESTAZIONE}{radice}")?;
        for c in &r.cartelle {
            writeln!(w, "{c}")?;
        }
        w.flush()?; // senza flush un errore di scrittura finale andrebbe perso
        w.get_ref().sync_all()
    })();
    if let Err(e) = scritto {
        let _ = fs::remove_file(&tmp); // solo il temporaneo appena fatto: la mappa buona resta
        return Err(e);
    }
    fs::rename(&tmp, &file)?;
    Ok((r.cartelle.len(), secondi, r.negate))
}

pub fn esegui(radici: &[String]) {
    for radice in radici {
        match salva_mappa(radice) {
            Ok((n, secondi, negate)) => println!(
                "{radice}  {n} cartelle in {secondi:.1} s  (accesso negato: {negate})  -> {}",
                file_mappa(radice).display()
            ),
            Err(e) => eprintln!("{radice}: errore {e}"),
        }
    }
}

#[cfg(test)]
mod prove {
    use super::{file_mappa, leggi_mappa, salva_mappa};

    #[test]
    fn mappe_distinte_per_cartelle_simili() {
        assert_ne!(file_mappa(r"C:\A-B"), file_mappa(r"C:\A B"));
        assert_eq!(file_mappa(r"C:\A B"), file_mappa(r"c:\a b\"));
        assert!(file_mappa(r"C:\").ends_with("mappa_C.txt"));
    }

    #[test]
    fn ogni_mappa_tiene_solo_la_sua_cartella() {
        let base = std::env::temp_dir().join(format!("fe_prova_scan_{}", std::process::id()));
        let (a, b) = (base.join("A-B"), base.join("A B"));
        std::fs::create_dir_all(a.join("solo_in_trattino")).unwrap();
        std::fs::create_dir_all(b.join("solo_in_spazio")).unwrap();
        let (ra, rb) = (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned());
        salva_mappa(&ra).unwrap();
        salva_mappa(&rb).unwrap();
        let ma = leggi_mappa(&ra).unwrap();
        let mb = leggi_mappa(&rb).unwrap();
        assert!(ma.iter().any(|c| c.ends_with("solo_in_trattino")) && !ma.iter().any(|c| c.ends_with("solo_in_spazio")));
        assert!(mb.iter().any(|c| c.ends_with("solo_in_spazio")) && !mb.iter().any(|c| c.ends_with("solo_in_trattino")));
        // una mappa di cartella senza intestazione (o di un'altra cartella) non si usa
        std::fs::write(file_mappa(&ra), format!("{rb}\n")).unwrap();
        assert!(leggi_mappa(&ra).is_none());
        // radice irraggiungibile: errore e la mappa di prima resta
        let sparita = base.join("non_esiste").to_string_lossy().into_owned();
        assert!(salva_mappa(&sparita).is_err());
        for r in [&ra, &rb] {
            let _ = std::fs::remove_file(file_mappa(r));
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}
