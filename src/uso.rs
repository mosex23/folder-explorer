// Registro d'uso: ogni 1,5 s guarda le cartelle aperte in Esplora risorse
// e conta +1 quando ne compare una nuova (finestra o scheda nuova, o navigazione).
// File: %LOCALAPPDATA%\FolderExplorer\uso.txt  -> "conteggio<TAB>ultimo_uso_unix<TAB>percorso"

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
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
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&resto[i + 1..i + 3], 16) {
                out.push(v);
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
        let ora: HashSet<String> = cartelle_aperte(&sw).into_iter().collect();
        let mut cambiato = false;
        for p in ora.difference(&prima) {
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
