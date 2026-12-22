// Tasto globale: un tasto o una combinazione tenuti premuti (Bloc Maiusc di serie) + una lettera.
// La combinazione si sceglie nelle Opzioni: si scrive (es. "Ctrl + Alt") o si registra premendola.
// Mentre è tenuta, le lettere vanno solo a Folder Explorer, non al programma aperto.
// Un tasto "normale" della combinazione (Bloc Maiusc, F13, Menu...) perde la sua funzione
// solo quando gli altri tasti della combinazione sono già premuti (da solo: sempre);
// Shift + Bloc Maiusc continua ad attivare il maiuscolo. Ctrl, Shift, Alt e Win funzionano come sempre.
//
// La combinazione è salvata in un u32: un codice di tasto per byte (fino a 4), es. 0x14 = Bloc Maiusc.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyNameTextW, GetKeyState, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_CAPITAL, VK_SHIFT, keybd_event,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, KBDLLHOOKSTRUCT, MSG, PostMessageW, SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use crate::testi::t;

pub enum Evento {
    /// combinazione tenuta + questa lettera (maiuscola, A-Z) o cifra (0-9)
    Lettera(char),
    /// combinazione tenuta + Backspace: togli l'ultima lettera scritta
    Indietro,
    /// combinazione lasciata
    Rilascio,
}

/// Nomi dei tasti: (codice, italiano, inglese). Ctrl/Shift/Alt senza lato = uno qualsiasi dei due.
const NOMI: &[(u32, &str, &str)] = &[
    (0x11, "Ctrl", "Ctrl"),
    (0x12, "Alt", "Alt"),
    (0x10, "Shift", "Shift"),
    (0x5B, "Win", "Win"),
    (0xA2, "Ctrl sinistro", "Left Ctrl"),
    (0xA3, "Ctrl destro", "Right Ctrl"),
    (0xA0, "Shift sinistro", "Left Shift"),
    (0xA1, "Shift destro", "Right Shift"),
    (0xA4, "Alt sinistro", "Left Alt"),
    (0xA5, "AltGr", "AltGr"),
    (0x5C, "Win destro", "Right Win"),
    (0x14, "Bloc Maiusc", "Caps Lock"),
    (0x5D, "Menu", "Menu"),
    (0x91, "Bloc Scorr", "Scroll Lock"),
    (0x2D, "Ins", "Insert"),
    (0x13, "Pausa", "Pause"),
    (0x90, "Bloc Num", "Num Lock"),
    (0x2C, "Stamp", "Print Screen"),
    (0x20, "Spazio", "Space"),
    (0x09, "Tab", "Tab"),
    (0x1B, "Esc", "Esc"),
    (0x0D, "Invio", "Enter"),
    (0x08, "Backspace", "Backspace"),
    (0x2E, "Canc", "Delete"),
    (0x24, "Home", "Home"),
    (0x23, "Fine", "End"),
    (0x21, "Pag Su", "Page Up"),
    (0x22, "Pag Giù", "Page Down"),
];

/// Altri modi di scrivere un tasto a mano.
const SINONIMI: &[(&str, u32)] = &[
    ("caps", 0x14),
    ("capslock", 0x14),
    ("blocmaiusc", 0x14),
    ("maiusc", 0x10),
    ("control", 0x11),
    ("altgr", 0xA5),
    ("windows", 0x5B),
    ("ctrldx", 0xA3),
    ("ctrlsx", 0xA2),
    ("shiftdx", 0xA1),
    ("shiftsx", 0xA0),
    ("altsx", 0xA4),
    ("rctrl", 0xA3),
    ("lctrl", 0xA2),
    ("rshift", 0xA1),
    ("lshift", 0xA0),
    ("lalt", 0xA4),
    ("ralt", 0xA5),
    ("scrolllock", 0x91),
    ("insert", 0x2D),
    ("canc", 0x2E),
    ("del", 0x2E),
];

static COMBINAZIONE: AtomicU32 = AtomicU32::new(0x14);
/// tasti della combinazione premuti adesso (un bit per posizione)
static PREMUTI: AtomicU32 = AtomicU32::new(0);
/// tasti "normali" della combinazione tenuti nascosti a Windows (un bit per posizione)
static NASCOSTI: AtomicU32 = AtomicU32::new(0);
static TENUTO: AtomicBool = AtomicBool::new(false);
/// lettere e cifre già giù (un bit per tasto da 0x30 a 0x5A): la ripetizione automatica non conta
static GIU: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static INVIO: OnceLock<Sender<Evento>> = OnceLock::new();

// registrazione dalla finestra Opzioni o Benvenuto
static REGISTRA: AtomicBool = AtomicBool::new(false);
static REG_FINESTRA: AtomicIsize = AtomicIsize::new(0);
static REG_MSG: AtomicU32 = AtomicU32::new(0);
/// (tasti registrati in ordine, tasti ancora giù)
static REG: Mutex<(Vec<u32>, Vec<u32>)> = Mutex::new((Vec::new(), Vec::new()));

pub fn codici(c: u32) -> Vec<u32> {
    (0..4).map(|i| (c >> (8 * i)) & 0xFF).filter(|&v| v != 0).collect()
}

fn impacchetta(v: &[u32]) -> u32 {
    v.iter().take(4).enumerate().fold(0, |c, (i, &k)| c | (k & 0xFF) << (8 * i))
}

fn e_modificatore(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

/// Il tasto premuto (sempre con il lato, es. Ctrl sinistro) va bene per questa voce della combinazione?
fn corrisponde(voce: u32, vk: u32) -> bool {
    voce == vk
        || match voce {
            0x10 => matches!(vk, 0xA0 | 0xA1),
            0x11 => matches!(vk, 0xA2 | 0xA3),
            0x12 => matches!(vk, 0xA4 | 0xA5),
            0x5B => vk == 0x5C,
            _ => false,
        }
}

/// Ordine di scrittura: Ctrl, Alt, Shift, Win, poi gli altri.
fn ordine(vk: u32) -> u32 {
    match vk {
        0x11 | 0xA2 | 0xA3 => 0,
        0x12 | 0xA4 | 0xA5 => 1,
        0x10 | 0xA0 | 0xA1 => 2,
        0x5B | 0x5C => 3,
        _ => 4,
    }
}

/// Cambia la combinazione da tenere premuta.
pub fn imposta(c: u32) {
    TENUTO.store(false, Ordering::SeqCst);
    PREMUTI.store(0, Ordering::SeqCst);
    NASCOSTI.store(0, Ordering::SeqCst);
    COMBINAZIONE.store(if c == 0 { 0x14 } else { c }, Ordering::SeqCst);
}

fn nome_tasto(vk: u32) -> String {
    if let Some(n) = NOMI.iter().find(|n| n.0 == vk) {
        return t(n.1, n.2).to_string();
    }
    if (0x70..=0x87).contains(&vk) {
        return format!("F{}", vk - 0x6F);
    }
    if (0x30..=0x39).contains(&vk) || (0x41..=0x5A).contains(&vk) {
        return char::from(vk as u8).to_string();
    }
    // nome dato da Windows (nella lingua della tastiera)
    unsafe {
        let sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        let mut buf = [0u16; 64];
        let n = GetKeyNameTextW((sc << 16) as i32, &mut buf);
        if n > 0 {
            return String::from_utf16_lossy(&buf[..n as usize]);
        }
    }
    format!("0x{vk:02X}")
}

/// Nome di una combinazione, es. "Ctrl + Alt".
pub fn nome_di(c: u32) -> String {
    codici(c).into_iter().map(nome_tasto).collect::<Vec<_>>().join(" + ")
}

/// Nome della combinazione scelta adesso, es. "Bloc Maiusc".
pub fn nome() -> String {
    nome_di(COMBINAZIONE.load(Ordering::SeqCst))
}

fn pulisci(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Legge una combinazione scritta a mano ("Ctrl + Alt", "F13", "Bloc Maiusc").
pub fn da_testo(s: &str) -> Option<u32> {
    let mut v = Vec::new();
    for pezzo in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        let p = pulisci(pezzo);
        let vk = NOMI
            .iter()
            .find(|n| pulisci(n.1) == p || pulisci(n.2) == p)
            .map(|n| n.0)
            .or_else(|| SINONIMI.iter().find(|s| s.0 == p).map(|s| s.1))
            .or_else(|| {
                let f = p.strip_prefix('f')?.parse::<u32>().ok()?;
                (1..=24).contains(&f).then_some(0x6F + f)
            })
            .or_else(|| {
                let c: Vec<char> = p.chars().collect();
                (c.len() == 1 && c[0].is_ascii_alphanumeric()).then(|| c[0].to_ascii_uppercase() as u32)
            })
            .or_else(|| (1..255).find(|&vk| pulisci(&nome_tasto(vk)) == p))?;
        if !v.contains(&vk) {
            v.push(vk);
        }
    }
    (!v.is_empty() && v.len() <= 4).then(|| impacchetta(&v))
}

/// Controlla che la combinazione si possa usare; altrimenti il motivo da mostrare.
pub fn controlla(c: u32) -> Result<(), String> {
    let v = codici(c);
    if v.is_empty() {
        return Err(t("Nessun tasto.", "No key.").into());
    }
    if v.iter().any(|vk| (0x41..=0x5A).contains(vk)) {
        return Err(t(
            "Le lettere non si possono usare: sono quelle che si premono dopo.",
            "Letters cannot be used: they are the ones you press afterwards.",
        )
        .into());
    }
    if let [vk] = v[..] {
        // da solo, un tasto che serve per scrivere o per le scorciatoie non va bene
        let per_scrivere = matches!(vk, 0x08 | 0x09 | 0x0D | 0x1B | 0x20 | 0x21..=0x28 | 0x2E | 0x30..=0x39 | 0x60..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2)
            || matches!(vk, 0x10..=0x12 | 0xA0 | 0xA2 | 0xA4 | 0x5B | 0x5C);
        if per_scrivere {
            return Err(t(
                "Questo tasto da solo serve per scrivere o per le scorciatoie: scegline un altro o aggiungi un secondo tasto (es. Ctrl + Alt).",
                "This key alone is used for typing or shortcuts: choose another one or add a second key (e.g. Ctrl + Alt).",
            )
            .into());
        }
    }
    Ok(())
}

/// Registra il prossimo tasto o combinazione premuti; alla fine manda `msg` a `finestra`
/// con wparam = combinazione (0 = annullato con Esc).
pub fn registra(finestra: HWND, msg: u32) {
    if let Ok(mut r) = REG.lock() {
        r.0.clear();
        r.1.clear();
    }
    REG_FINESTRA.store(finestra.0 as isize, Ordering::SeqCst);
    REG_MSG.store(msg, Ordering::SeqCst);
    REGISTRA.store(true, Ordering::SeqCst);
}

/// Smette di registrare (finestra chiusa).
pub fn smetti() {
    REGISTRA.store(false, Ordering::SeqCst);
}

fn fine_registrazione(c: u32) {
    REGISTRA.store(false, Ordering::SeqCst);
    let f = HWND(REG_FINESTRA.load(Ordering::SeqCst) as *mut _);
    unsafe {
        let _ = PostMessageW(Some(f), REG_MSG.load(Ordering::SeqCst), WPARAM(c as usize), LPARAM(0));
    }
}

/// Un tasto durante la registrazione: li raccoglie finché sono tutti lasciati.
fn registra_tasto(k: &KBDLLHOOKSTRUCT, giu: bool) {
    let vk = k.vkCode;
    // AltGr manda anche un Ctrl sinistro finto: lo si ignora
    if vk == 0xA2 && k.scanCode == 0x21D {
        return;
    }
    let Ok(mut r) = REG.lock() else { return };
    if giu {
        if vk == 0x1B && r.0.is_empty() {
            drop(r);
            fine_registrazione(0);
            return;
        }
        if (0x41..=0x5A).contains(&vk) {
            return; // le lettere non fanno parte della combinazione
        }
        if !r.0.contains(&vk) && r.0.len() < 4 {
            r.0.push(vk);
        }
        if !r.1.contains(&vk) {
            r.1.push(vk);
        }
    } else {
        r.1.retain(|&x| x != vk);
        if r.1.is_empty() && !r.0.is_empty() {
            let mut v = r.0.clone();
            // in una combinazione Ctrl/Alt/Shift/Win valgono da tutti e due i lati
            if v.len() > 1 {
                for x in v.iter_mut() {
                    *x = match *x {
                        0xA0 | 0xA1 => 0x10,
                        0xA2 | 0xA3 => 0x11,
                        0xA4 | 0xA5 => 0x12,
                        0x5C => 0x5B,
                        o => o,
                    };
                }
                v.dedup();
            }
            v.sort_by_key(|&x| ordine(x));
            drop(r);
            fine_registrazione(impacchetta(&v));
        }
    }
}

fn manda(e: Evento) {
    if let Some(s) = INVIO.get() {
        let _ = s.send(e);
    }
}

// Chiamata da Windows a ogni tasto: deve essere velocissima.
unsafe extern "system" fn gancio(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == 0 {
        let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let giu = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let vk = k.vkCode;
        if REGISTRA.load(Ordering::SeqCst) {
            registra_tasto(k, giu);
            return LRESULT(1); // durante la registrazione i tasti non vanno ai programmi
        }
        let comb = codici(COMBINAZIONE.load(Ordering::SeqCst));
        let tutti = (1u32 << comb.len()) - 1;

        if let Some(i) = comb.iter().position(|&c| corrisponde(c, vk)) {
            let bit = 1u32 << i;
            let normale = !e_modificatore(comb[i]);
            if giu {
                let premuti = PREMUTI.load(Ordering::SeqCst);
                // Shift + Bloc Maiusc passa a Windows (maiuscolo normale)
                let shift_caps = comb.len() == 1
                    && vk == VK_CAPITAL.0 as u32
                    && !TENUTO.load(Ordering::SeqCst)
                    && unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                if shift_caps {
                    return unsafe { CallNextHookEx(None, code, wparam, lparam) };
                }
                let altri_premuti = premuti | bit == tutti;
                PREMUTI.fetch_or(bit, Ordering::SeqCst);
                if altri_premuti {
                    TENUTO.store(true, Ordering::SeqCst); // anche la ripetizione automatica finisce qui
                }
                if normale && (altri_premuti || NASCOSTI.load(Ordering::SeqCst) & bit != 0) {
                    NASCOSTI.fetch_or(bit, Ordering::SeqCst);
                    return LRESULT(1);
                }
            } else {
                PREMUTI.fetch_and(!bit, Ordering::SeqCst);
                if TENUTO.swap(false, Ordering::SeqCst) {
                    GIU.store(0, Ordering::SeqCst);
                    manda(Evento::Rilascio);
                }
                if NASCOSTI.fetch_and(!bit, Ordering::SeqCst) & bit != 0 {
                    return LRESULT(1);
                }
            }
        } else if TENUTO.load(Ordering::SeqCst) && (vk == 0x08 || (0x30..=0x39).contains(&vk) || (0x41..=0x5A).contains(&vk)) {
            let bit = if vk == 0x08 { 0 } else { 1u64 << (vk - 0x30 + 1) };
            let gia_giu = bit != 0 && GIU.load(Ordering::SeqCst) & bit != 0;
            if !giu {
                GIU.fetch_and(!bit, Ordering::SeqCst);
            } else if !gia_giu {
                GIU.fetch_or(bit, Ordering::SeqCst);
                manda(if vk == 0x08 { Evento::Indietro } else { Evento::Lettera(char::from(vk as u8)) });
                // con Alt o Win tenuti, un tasto "vuoto" evita che si apra il menu o Start al rilascio
                if comb.iter().any(|&c| matches!(c, 0x12 | 0xA4 | 0x5B | 0x5C)) {
                    unsafe {
                        keybd_event(0xE8, 0, Default::default(), 0);
                        keybd_event(0xE8, 0, KEYEVENTF_KEYUP, 0);
                    }
                }
            }
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Avvia l'ascolto della tastiera in un thread a parte; gli eventi arrivano dal Receiver.
pub fn avvia() -> Receiver<Evento> {
    let (tx, rx) = channel();
    INVIO.set(tx).ok().expect("tasti::avvia chiamata due volte");
    std::thread::spawn(|| unsafe {
        let _h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(gancio), None, 0).expect("impossibile agganciare la tastiera");
        // il gancio funziona solo finché questo thread smista i messaggi
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
    });
    rx
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn nomi_scritti_a_mano() {
        assert_eq!(da_testo("Bloc Maiusc"), Some(0x14));
        assert_eq!(da_testo("caps lock"), Some(0x14));
        assert_eq!(da_testo("Ctrl + Alt"), Some(0x11 | 0x12 << 8));
        assert_eq!(da_testo("F13"), Some(0x7C));
        assert_eq!(da_testo("AltGr"), Some(0xA5));
        assert_eq!(da_testo("ctrl destro"), Some(0xA3));
        assert_eq!(da_testo("Right Ctrl"), Some(0xA3));
        assert_eq!(da_testo("boh"), None);
        assert_eq!(da_testo(&nome_di(0x11 | 0x10 << 8)), Some(0x11 | 0x10 << 8));
    }

    #[test]
    fn combinazioni_vietate() {
        assert!(controlla(0x14).is_ok());
        assert!(controlla(0x11 | 0x12 << 8).is_ok());
        assert!(controlla(0xA3).is_ok());
        assert!(controlla(0x11).is_err()); // Ctrl da solo
        assert!(controlla(0x20).is_err()); // spazio
        assert!(controlla(0x11 | 0x41 << 8).is_err()); // con una lettera
    }
}
