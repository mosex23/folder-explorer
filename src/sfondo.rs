// Lavori in sottofondo mentre il programma è acceso:
//   - conta le cartelle aperte in Esplora risorse (registro d'uso)
//   - tiene aggiornata la mappa di tutti i dischi locali e di rete (una volta al giorno)
//   - "Avvia con Windows" (chiave Run dell'utente nel registro)

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteValueW, RegGetValueW,
    RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOTE};
use windows::core::{HSTRING, w};

/// true = c'è una mappa nuova (o un'altra scelta dei dischi): l'indice va rifatto
pub static MAPPE_NUOVE: AtomicBool = AtomicBool::new(false);
/// indice rifatto in sottofondo, pronto da prendere alla prossima lettera
pub static INDICE_NUOVO: Mutex<Option<crate::cerca::Indice>> = Mutex::new(None);
/// true = rifare subito la mappa dei dischi scelti (pulsante nelle Opzioni, fine del Benvenuto)
pub static RIFAI_MAPPA: AtomicBool = AtomicBool::new(false);
/// true = è cambiata la scelta dei dischi: leggere subito quelli senza mappa
pub static SVEGLIA: AtomicBool = AtomicBool::new(false);

// avanzamento della lettura, per l'icona vicino all'orologio
/// true mentre si leggono i dischi
pub static IN_CORSO: AtomicBool = AtomicBool::new(false);
/// cartelle trovate finora in questa lettura
pub static TROVATE: AtomicUsize = AtomicUsize::new(0);
/// cartelle attese (dalle mappe precedenti); 0 = non si sa (prima lettura)
pub static ATTESE: AtomicUsize = AtomicUsize::new(0);
/// disco o cartella che si sta leggendo
pub static DISCO: Mutex<String> = Mutex::new(String::new());

/// Righe della mappa precedente (None se non c'è).
fn righe(radice: &str) -> Option<usize> {
    std::fs::read(crate::scan::file_mappa(radice)).ok().map(|b| b.iter().filter(|&&c| c == b'\n').count())
}

/// Ogni quanto rileggere un disco
const ETA_MASSIMA: Duration = Duration::from_secs(24 * 3600);

/// Dischi fissi e di rete, es. ["C:\\", "D:\\", "N:\\"].
/// Con la variabile d'ambiente FOLDER_EXPLORER_DISCHI (es. "X") solo quei dischi (per prove e immagini).
pub fn dischi() -> Vec<String> {
    if let Ok(v) = std::env::var("FOLDER_EXPLORER_DISCHI") {
        return v.chars().filter(char::is_ascii_alphabetic).map(|c| format!("{}:\\", c.to_ascii_uppercase())).collect();
    }
    let maschera = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| maschera & (1 << i) != 0)
        .map(|i| format!("{}:\\", char::from(b'A' + i as u8)))
        .filter(|d| {
            let tipo = unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) };
            tipo == DRIVE_FIXED || tipo == DRIVE_REMOTE
        })
        .collect()
}

fn manca(radice: &str) -> bool {
    !crate::scan::file_mappa(radice).exists()
}

fn da_rifare(radice: &str) -> bool {
    let eta = std::fs::metadata(crate::scan::file_mappa(radice))
        .and_then(|m| m.modified())
        .map(|t| SystemTime::now().duration_since(t).unwrap_or_default());
    eta.map(|e| e > ETA_MASSIMA).unwrap_or(true)
}

pub fn avvia() {
    // exe spostato: "Avvia con Windows" punta di nuovo al posto giusto
    // (solo a programma configurato: al primo avvio non si scrive niente finché non si conferma)
    if crate::impostazioni::leggi().configurato && avvio_automatico() {
        imposta_avvio_automatico(true);
    }
    std::thread::spawn(|| {
        // la cronologia delle cartelle aperte parte solo dopo la conferma nel Benvenuto
        while !crate::impostazioni::leggi().configurato {
            std::thread::sleep(Duration::from_secs(1));
        }
        // se Esplora risorse non risponde, riprova più tardi
        loop {
            // anche se qualcosa va storto (errore o panic) il conteggio riparte
            let _ = std::panic::catch_unwind(crate::uso::osserva);
            std::thread::sleep(Duration::from_secs(30));
        }
    });
    // rifà l'indice qui e non quando si preme una lettera: con mappe grandi ci vuole un attimo
    std::thread::spawn(|| {
        loop {
            if MAPPE_NUOVE.swap(false, Ordering::SeqCst) {
                let indice = crate::cerca::carica(&crate::uso::carica());
                if let Ok(mut x) = INDICE_NUOVO.lock() {
                    *x = Some(indice);
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    });
    std::thread::spawn(|| {
        loop {
            let imp = crate::impostazioni::leggi();
            if !imp.configurato {
                // primo avvio: aspetta che nel Benvenuto si scelgano i dischi
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
            let forza = RIFAI_MAPPA.swap(false, Ordering::SeqCst);
            let (mut cartelle, mut avvisa) = (0usize, forza);
            let da_fare: Vec<String> = imp.radici().into_iter().filter(|d| forza || da_rifare(d)).collect();
            if !da_fare.is_empty() {
                // totale atteso = mappe precedenti; se ne manca anche una sola non si sa
                let attese: Option<usize> = da_fare.iter().map(|d| righe(d)).sum();
                ATTESE.store(attese.unwrap_or(0), Ordering::SeqCst);
                TROVATE.store(0, Ordering::SeqCst);
                IN_CORSO.store(true, Ordering::SeqCst);
                crate::vassoio::avanzamento(true);
                for d in da_fare {
                    if let Ok(mut x) = DISCO.lock() {
                        x.clone_from(&d);
                    }
                    let nuova = manca(&d);
                    if let Ok((n, _, _)) = crate::scan::salva_mappa(&d) {
                        MAPPE_NUOVE.store(true, Ordering::SeqCst);
                        cartelle += n;
                        avvisa |= nuova;
                    }
                }
                IN_CORSO.store(false, Ordering::SeqCst);
                crate::vassoio::avanzamento(false);
            }
            if avvisa && cartelle > 0 {
                crate::vassoio::mappa_pronta(cartelle);
            }
            // aspetta un'ora, ma riparte subito se si chiede di rifare la mappa
            for _ in 0..3600 {
                if RIFAI_MAPPA.load(Ordering::SeqCst) || SVEGLIA.swap(false, Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    });
}

// ---------- Avvia con Windows ----------

const CHIAVE_RUN: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NOME: windows::core::PCWSTR = w!("FolderExplorer");

pub fn avvio_automatico() -> bool {
    let mut dim = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, CHIAVE_RUN, NOME, RRF_RT_REG_SZ, None, None, Some(&mut dim)) == ERROR_SUCCESS }
}

pub fn imposta_avvio_automatico(acceso: bool) {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, CHIAVE_RUN, None, KEY_SET_VALUE | KEY_READ, &mut k) != ERROR_SUCCESS {
            return;
        }
        if acceso {
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            let valore: Vec<u16> = format!("\"{exe}\"").encode_utf16().chain(std::iter::once(0)).collect();
            let byte = std::slice::from_raw_parts(valore.as_ptr() as *const u8, valore.len() * 2);
            let _ = RegSetValueExW(k, NOME, None, REG_SZ, Some(byte));
        } else {
            let _ = RegDeleteValueW(k, NOME);
        }
        let _ = RegCloseKey(k);
    }
}
