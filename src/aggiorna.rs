// Versioni nuove: una volta al giorno chiede a GitHub qual è l'ultima release
// e, se è più nuova di questa, lo dice con un avviso vicino all'orologio
// (clic sull'avviso o voce nel menu dell'icona = pagina per scaricarla).
// Si spegne nelle Opzioni ("Avvisami delle versioni nuove").

use std::sync::Mutex;
use std::time::Duration;

use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::core::{PCWSTR, w};

pub const PAGINA: &str = "https://github.com/mosex23/folder-explorer/releases/latest";

/// ultima versione trovata più nuova di questa (es. "0.1.5")
pub static NUOVA: Mutex<Option<String>> = Mutex::new(None);

/// "v0.1.4" o "0.1.4" -> (0, 1, 4)
pub fn numeri(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim().trim_start_matches(['v', 'V']).split('.').map(|x| x.parse::<u32>().ok());
    Some((p.next()??, p.next()??, p.next().flatten().unwrap_or(0)))
}

/// Il valore di "tag_name" nella risposta JSON di GitHub.
pub fn tag_da_json(json: &str) -> Option<String> {
    let dopo = &json[json.find("\"tag_name\"")? + 10..];
    let dopo = &dopo[dopo.find('"')? + 1..];
    Some(dopo[..dopo.find('"')?].to_string())
}

/// GET https://api.github.com/... : (codice HTTP, testo).
fn scarica(percorso: &str) -> Option<(u32, String)> {
    unsafe {
        let sessione = WinHttpOpen(w!("FolderExplorer"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if sessione.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(sessione, 10_000, 10_000, 10_000, 15_000);
        let mut esito = None;
        let conn = WinHttpConnect(sessione, w!("api.github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if !conn.is_null() {
            let percorso = windows::core::HSTRING::from(percorso);
            let rich = WinHttpOpenRequest(conn, w!("GET"), &percorso, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE);
            if !rich.is_null() {
                if WinHttpSendRequest(rich, None, None, 0, 0, 0).is_ok() && WinHttpReceiveResponse(rich, std::ptr::null_mut()).is_ok() {
                    let mut codice = 0u32;
                    let mut dim = 4u32;
                    let _ = WinHttpQueryHeaders(
                        rich,
                        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                        PCWSTR::null(),
                        Some(&mut codice as *mut u32 as *mut _),
                        &mut dim,
                        std::ptr::null_mut(),
                    );
                    let mut dati = Vec::new();
                    let mut buf = [0u8; 8192];
                    loop {
                        let mut letti = 0u32;
                        if WinHttpReadData(rich, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut letti).is_err() || letti == 0 {
                            break;
                        }
                        dati.extend_from_slice(&buf[..letti as usize]);
                        if dati.len() > 1_000_000 {
                            break; // risposta strana: basta così
                        }
                    }
                    esito = Some((codice, String::from_utf8_lossy(&dati).into_owned()));
                }
                let _ = WinHttpCloseHandle(rich);
            }
            let _ = WinHttpCloseHandle(conn);
        }
        let _ = WinHttpCloseHandle(sessione);
        esito
    }
}

/// Chiede a GitHub l'ultima versione: Some(versione) se è più nuova di questa.
fn controlla() -> Option<String> {
    let (codice, json) = scarica("/repos/mosex23/folder-explorer/releases/latest")?;
    if codice != 200 {
        return None;
    }
    let tag = tag_da_json(&json)?;
    let questa = numeri(env!("CARGO_PKG_VERSION"))?;
    (numeri(&tag)? > questa).then(|| tag.trim_start_matches(['v', 'V']).to_string())
}

/// Thread in sottofondo: primo controllo un minuto dopo l'avvio, poi una volta al giorno.
pub fn avvia() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(60));
        let mut avvisata = String::new();
        loop {
            let imp = crate::impostazioni::leggi();
            if imp.configurato && imp.versioni {
                if let Some(v) = controlla() {
                    if let Ok(mut n) = NUOVA.lock() {
                        *n = Some(v.clone());
                    }
                    if v != avvisata {
                        crate::vassoio::avviso_versione(&v);
                        avvisata = v;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(24 * 3600));
        }
    });
}

#[cfg(test)]
mod prove {
    use super::{numeri, tag_da_json};

    #[test]
    fn versioni() {
        assert_eq!(numeri("v0.1.4"), Some((0, 1, 4)));
        assert_eq!(numeri("0.2"), Some((0, 2, 0)));
        assert!(numeri("v0.1.10") > numeri("0.1.9"));
        assert_eq!(numeri("ciao"), None);
        assert_eq!(tag_da_json(r#"{"url":"x","tag_name": "v0.1.4","name":"y"}"#).as_deref(), Some("v0.1.4"));
        assert_eq!(tag_da_json("{}"), None);
    }

    /// Chiede davvero a GitHub (serve internet): cargo test -- --ignored
    #[test]
    #[ignore]
    fn chiede_a_github() {
        let (codice, json) = super::scarica("/repos/mosex23/folder-explorer/releases/latest").expect("nessuna risposta");
        assert_eq!(codice, 200);
        let tag = tag_da_json(&json).expect("niente tag_name");
        println!("ultima release su GitHub: {tag}");
        assert!(numeri(&tag).is_some());
    }
}
