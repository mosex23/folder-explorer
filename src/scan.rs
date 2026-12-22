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
    negate: usize,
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
                    let mut mie = Risultato { cartelle: Vec::new(), negate: 0 };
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
                            Err(_) => mie.negate += 1,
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

    let mut tot = Risultato { cartelle: Vec::new(), negate: 0 };
    for p in parziali {
        tot.cartelle.extend(p.cartelle);
        tot.negate += p.negate;
    }
    tot.cartelle.sort_unstable();
    tot
}

/// File della mappa di un disco: "C:\" -> mappa_C.txt
pub fn file_mappa(radice: &str) -> PathBuf {
    // disco intero: mappa_C.txt; una cartella: mappa_C_Lavoro_Progetti.txt
    let pulito: String = radice
        .trim_end_matches('\\')
        .chars()
        .filter(|&c| c != ':')
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    crate::cartella_dati().join(format!("mappa_{}.txt", pulito.to_uppercase()))
}

/// Scansiona un disco e salva la mappa. Restituisce (cartelle, secondi, accessi negati).
pub fn salva_mappa(radice: &str) -> std::io::Result<(usize, f64, usize)> {
    // disco non raggiungibile (es. NAS spento): errore, e resta l'ultima mappa buona
    fs::read_dir(radice)?;
    let inizio = Instant::now();
    let mut r = scansiona(PathBuf::from(radice));
    // una cartella scelta da sola (non un disco intero) fa parte della sua mappa
    if radice.trim_end_matches('\\').len() > 2 {
        r.cartelle.insert(0, radice.trim_end_matches('\\').to_string());
    }
    let secondi = inizio.elapsed().as_secs_f64();
    // scrive su un file temporaneo e poi lo rinomina, così chi legge non trova mai mezza mappa
    let file = file_mappa(radice);
    let tmp = file.with_extension("tmp");
    {
        let mut w = BufWriter::new(fs::File::create(&tmp)?);
        for c in &r.cartelle {
            writeln!(w, "{c}")?;
        }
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
