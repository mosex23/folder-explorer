// Registro d'uso: ogni 1,5 s guarda le cartelle aperte in Esplora risorse
// e conta +1 quando ne compare una nuova (finestra o scheda nuova, o navigazione).
// File: %LOCALAPPDATA%\FolderExplorer\uso.txt  -> "conteggio<TAB>ultimo_uso_unix<TAB>percorso"

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, ShellWindows};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::core::Interface;

/// VARIANT con un numero intero (indice della finestra)
fn variant_intero(i: i32) -> VARIANT {
    let mut v = VARIANT::default();
    unsafe {
        (*v.Anonymous.Anonymous).vt = VT_I4;
        (*v.Anonymous.Anonymous).Anonymous.lVal = i;
    }
    v
}

/// true = svuotare la cronologia (pulsante nelle Opzioni)
pub static CANCELLA: AtomicBool = AtomicBool::new(false);

pub struct Voce {
    pub percorso: String,
    pub conteggio: u64,
    pub ultimo: u64,
}

/// chiave = percorso in minuscolo (Windows non distingue maiuscole)
pub type Registro = HashMap<String, Voce>;

fn file_uso() -> PathBuf {
    crate::cartella_dati().join("uso.txt")
}

pub fn carica() -> Registro {
    let mut r = Registro::new();
    let Ok(testo) = fs::read_to_string(file_uso()) else { return r };
    for riga in testo.lines() {
        let mut parti = riga.splitn(3, '\t');
        let (Some(c), Some(u), Some(p)) = (parti.next(), parti.next(), parti.next()) else { continue };
        let (Ok(conteggio), Ok(ultimo)) = (c.parse(), u.parse()) else { continue };
        r.insert(p.to_lowercase(), Voce { percorso: p.to_string(), conteggio, ultimo });
    }
    r
}

fn salva(r: &Registro) {
    let mut voci: Vec<&Voce> = r.values().collect();
    voci.sort_by(|a, b| b.conteggio.cmp(&a.conteggio));
    let testo: String = voci
        .iter()
        .map(|v| format!("{}\t{}\t{}\n", v.conteggio, v.ultimo, v.percorso))
        .collect();
    // scrive su un file temporaneo e poi lo rinomina, così non resta mai mezzo scritto
    let tmp = file_uso().with_extension("tmp");
    if fs::write(&tmp, testo).is_ok() {
        let _ = fs::rename(&tmp, file_uso());
    }
}

/// "file:///C:/Users/Ren%C3%A9" -> "C:\Users\René" ; "file://server/share" -> "\\server\share"
fn url_a_percorso(url: &str) -> Option<String> {
    let resto = if let Some(r) = url.strip_prefix("file:///") {
        r.to_string()
    } else if let Some(r) = url.strip_prefix("file://") {
        format!("//{r}")
    } else {
        return None; // "Questo PC", Raccolte, ecc.
    };
    // decodifica %XX (byte UTF-8)
    let b = resto.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        // si guardano i byte, non il testo: dopo "%" può esserci un carattere non ASCII
        let cifra = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (cifra(b[i + 1]), cifra(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    let mut p = String::from_utf8_lossy(&out).replace('/', "\\");
    if p.len() == 2 && p.ends_with(':') {
        p.push('\\'); // radice del disco: "C:" -> "C:\"
    } else if p.len() > 3 {
        p = p.trim_end_matches('\\').to_string();
    }
    Some(p)
}

/// Cartelle aperte adesso in tutte le finestre/schede di Esplora risorse.
fn cartelle_aperte(sw: &IShellWindows) -> Vec<String> {
    let mut v = Vec::new();
    let n = unsafe { sw.Count() }.unwrap_or(0);
    for i in 0..n {
        let Ok(disp) = (unsafe { sw.Item(&variant_intero(i)) }) else { continue };
        let Ok(wb) = disp.cast::<IWebBrowser2>() else { continue };
        let Ok(url) = (unsafe { wb.LocationURL() }) else { continue };
        if let Some(p) = url_a_percorso(&url.display().to_string()) {
            v.push(p);
        }
    }
    v
}

fn adesso() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn osserva() -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let sw: IShellWindows = unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)? };

    let mut registro = carica();
    // le cartelle già aperte all'avvio non si contano (erano già state contate prima)
    let mut prima: HashSet<String> = cartelle_aperte(&sw).into_iter().collect();
    println!("Osservo Esplora risorse (Ctrl+C per uscire). Registro: {}", file_uso().display());

    loop {
        // "Cancella la cronologia" nelle Opzioni
        if CANCELLA.swap(false, Ordering::SeqCst) {
            registro.clear();
            salva(&registro);
        }
        let ora: HashSet<String> = cartelle_aperte(&sw).into_iter().collect();
        let mut cambiato = false;
        let nuove: Vec<&String> = ora.difference(&prima).collect();
        // si ricordano solo le cartelle dentro i dischi e le cartelle scelti
        let selezione = if nuove.is_empty() { None } else { Some(crate::cerca::Selezione::attuale()) };
        for p in nuove {
            if !selezione.as_ref().is_some_and(|s| s.contiene(&p.to_lowercase())) {
                continue;
            }
            let voce = registro.entry(p.to_lowercase()).or_insert(Voce {
                percorso: p.clone(),
                conteggio: 0,
                ultimo: 0,
            });
            voce.conteggio += 1;
            voce.ultimo = adesso();
            println!("{:>4}  {}", voce.conteggio, voce.percorso);
            cambiato = true;
        }
        if cambiato {
            salva(&registro);
        }
        prima = ora;
        std::thread::sleep(Duration::from_millis(1500));
    }
}

#[cfg(test)]
mod prove {
    use super::url_a_percorso;

    #[test]
    fn percorsi_da_esplora_risorse() {
        assert_eq!(url_a_percorso("file:///C:/Users/Ren%C3%A9").as_deref(), Some("C:\\Users\\René"));
        assert_eq!(url_a_percorso("file:///C:").as_deref(), Some("C:\\"));
        assert_eq!(url_a_percorso("file://server/share/a%20b").as_deref(), Some("\\\\server\\share\\a b"));
        assert_eq!(url_a_percorso("::{20D04FE0}"), None);
        // "%" seguito da caratteri non ASCII o finale: niente blocco, resta com'è
        assert_eq!(url_a_percorso("file:///C:/50%èé").as_deref(), Some("C:\\50%èé"));
        assert_eq!(url_a_percorso("file:///C:/x%").as_deref(), Some("C:\\x%"));
    }
}
