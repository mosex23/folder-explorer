// Albero "Dischi e cartelle da mappare", come quello di Windows:
// unità con la loro icona e una casella; col [+] si aprono le cartelle.
// Spuntare una voce = mappare quella cartella con tutte le sottocartelle.
// Scelta salvata come "*" (tutti i dischi) oppure percorsi separati da ";".

use std::cell::{Cell, RefCell};
use std::os::windows::fs::MetadataExt;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_FLAGS_AND_ATTRIBUTES};
use windows::Win32::UI::Controls::{
    HTREEITEM, NMHDR, NMTREEVIEWW, NMTVITEMCHANGE, TVE_EXPAND, TVGN_CHILD, TVGN_NEXT, TVGN_PARENT, TVGN_ROOT,
    TVI_LAST, TVI_ROOT, TVIF_CHILDREN, TVIF_HANDLE, TVIF_IMAGE, TVIF_PARAM, TVIF_SELECTEDIMAGE, TVIF_STATE, TVIF_TEXT,
    TVINSERTSTRUCTW, TVINSERTSTRUCTW_0, TVIS_STATEIMAGEMASK, TVITEMEXW_CHILDREN, TVITEMW, TVM_ENSUREVISIBLE, TVM_EXPAND, TVM_GETNEXTITEM,
    TVM_INSERTITEMW, TVM_SETIMAGELIST, TVM_SETITEMW, TVN_ITEMCHANGEDW, TVN_ITEMEXPANDINGW, TVS_CHECKBOXES,
    TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, TVS_SHOWSELALWAYS, TVSIL_NORMAL, TREE_VIEW_ITEM_STATE_FLAGS,
};
use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_DISPLAYNAME, SHGFI_FLAGS, SHGFI_SMALLICON, SHGFI_SYSICONINDEX, SHGFI_USEFILEATTRIBUTES,
    SHGetFileInfoW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, SendMessageW, SetWindowLongPtrW, WS_TABSTOP, WS_VSCROLL,
};
use windows::core::{HSTRING, PWSTR, w};

use crate::vassoio::Finestra;

const TVM_GETITEMSTATE: u32 = 0x1100 + 39;
const SISTEMA: u32 = 0x4;
const COLLEGAMENTO: u32 = 0x400;

thread_local! {
    /// percorso di ogni voce (lParam = indice) e se le sue sottocartelle sono già state lette
    static VOCI: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
    /// true mentre il programma cambia le caselle da sé (per ignorare le notifiche)
    static OCCUPATO: Cell<bool> = const { Cell::new(false) };
}

/// Separatore dei percorsi nelle impostazioni: "|" non può stare nel nome di una cartella di Windows.
pub const SEPARATORE: char = '|';

/// true per un percorso completo: "C:\..." oppure "\\server\cartella".
pub fn assoluto(p: &str) -> bool {
    let b = p.as_bytes();
    let disco = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    let rete = p.len() > 2 && p.starts_with("\\\\") && !p[2..].starts_with('\\');
    disco || rete
}

/// Percorsi scelti in una stringa delle impostazioni ("*" = tutti i dischi, altrimenti separati da "|").
/// I percorsi non completi si scartano.
pub fn radici(scelta: &str) -> Vec<String> {
    if scelta.trim() == "*" {
        return crate::sfondo::dischi();
    }
    scelta.split(SEPARATORE).map(str::trim).filter(|p| assoluto(p)).map(str::to_string).collect()
}

/// Scelta salvata dalle versioni 0.1.x (chiave "dischi"): "*", lettere "C,D" oppure percorsi separati da ";".
/// Restituisce la scelta nel formato nuovo e true se qualche pezzo non era chiaro (da far riconfermare):
/// i pezzi non chiari si scartano, così la scelta non si allarga mai.
pub fn da_vecchio_formato(v: &str) -> (String, bool) {
    let v = v.trim();
    if v == "*" {
        return ("*".into(), false);
    }
    let pezzi: Vec<&str> = v.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()).collect();
    // solo lettere di dischi (formato più vecchio): vale solo se tutto il valore è fatto così
    if !pezzi.is_empty() && pezzi.iter().all(|p| p.len() == 1 && p.as_bytes()[0].is_ascii_alphabetic()) {
        let dischi: Vec<String> = pezzi.iter().map(|p| format!("{}:\\", p.to_ascii_uppercase())).collect();
        return (dischi.join(&SEPARATORE.to_string()), false);
    }
    // 0.1.x salvava i percorsi separati da ";" (che però può stare nel nome di una cartella)
    let tutti: Vec<&str> = v.split(';').map(str::trim).filter(|p| !p.is_empty()).collect();
    let buoni: Vec<&str> = tutti.iter().copied().filter(|p| assoluto(p)).collect();
    (buoni.join(&SEPARATORE.to_string()), buoni.len() != tutti.len())
}

fn uguali(a: &str, b: &str) -> bool {
    a.trim_end_matches('\\').eq_ignore_ascii_case(b.trim_end_matches('\\'))
}

fn info(percorso: &str, attributi: u32, flag: SHGFI_FLAGS) -> SHFILEINFOW {
    let mut sfi = SHFILEINFOW::default();
    unsafe {
        SHGetFileInfoW(
            &HSTRING::from(percorso),
            FILE_FLAGS_AND_ATTRIBUTES(attributi),
            Some(&mut sfi),
            size_of::<SHFILEINFOW>() as u32,
            flag | SHGFI_SYSICONINDEX | SHGFI_SMALLICON,
        );
    }
    sfi
}

fn testo_di(sfi: &SHFILEINFOW) -> String {
    let n = sfi.szDisplayName.iter().position(|&c| c == 0).unwrap_or(0);
    String::from_utf16_lossy(&sfi.szDisplayName[..n])
}

fn stato(spunta: bool) -> u32 {
    (if spunta { 2 } else { 1 }) << 12
}

fn inserisci(albero: HWND, padre: HTREEITEM, testo: &str, icona: i32, percorso: String, spunta: bool) -> HTREEITEM {
    let indice = VOCI.with(|v| {
        let mut v = v.borrow_mut();
        v.push((percorso, false));
        v.len() - 1
    });
    let mut t: Vec<u16> = testo.encode_utf16().chain([0]).collect();
    let ins = TVINSERTSTRUCTW {
        hParent: padre,
        hInsertAfter: TVI_LAST,
        Anonymous: TVINSERTSTRUCTW_0 {
            item: TVITEMW {
                mask: TVIF_TEXT | TVIF_IMAGE | TVIF_SELECTEDIMAGE | TVIF_PARAM | TVIF_CHILDREN | TVIF_STATE,
                pszText: PWSTR(t.as_mut_ptr()),
                iImage: icona,
                iSelectedImage: icona,
                cChildren: TVITEMEXW_CHILDREN(1),
                lParam: LPARAM(indice as isize),
                state: TREE_VIEW_ITEM_STATE_FLAGS(stato(spunta)),
                stateMask: TVIS_STATEIMAGEMASK,
                ..Default::default()
            },
        },
    };
    let r = unsafe { SendMessageW(albero, TVM_INSERTITEMW, None, Some(LPARAM(&ins as *const _ as isize))) };
    HTREEITEM(r.0)
}

fn prossima(albero: HWND, voce: HTREEITEM, come: u32) -> Option<HTREEITEM> {
    let r = unsafe { SendMessageW(albero, TVM_GETNEXTITEM, Some(WPARAM(come as usize)), Some(LPARAM(voce.0))) };
    (r.0 != 0).then_some(HTREEITEM(r.0))
}

fn figli(albero: HWND, voce: HTREEITEM) -> Vec<HTREEITEM> {
    let mut v = Vec::new();
    let mut f = prossima(albero, voce, TVGN_CHILD);
    while let Some(x) = f {
        v.push(x);
        f = prossima(albero, x, TVGN_NEXT);
    }
    v
}

fn radici_albero(albero: HWND) -> Vec<HTREEITEM> {
    let mut v = Vec::new();
    let mut f = prossima(albero, HTREEITEM(0), TVGN_ROOT);
    while let Some(x) = f {
        v.push(x);
        f = prossima(albero, x, TVGN_NEXT);
    }
    v
}

fn spuntata(albero: HWND, voce: HTREEITEM) -> bool {
    let s = unsafe {
        SendMessageW(albero, TVM_GETITEMSTATE, Some(WPARAM(voce.0 as usize)), Some(LPARAM(TVIS_STATEIMAGEMASK.0 as isize)))
    };
    (s.0 as u32 & 0xF000) >> 12 == 2
}

fn segna(albero: HWND, voce: HTREEITEM, spunta: bool) {
    let it = TVITEMW {
        mask: TVIF_STATE | TVIF_HANDLE,
        hItem: voce,
        state: TREE_VIEW_ITEM_STATE_FLAGS(stato(spunta)),
        stateMask: TVIS_STATEIMAGEMASK,
        ..Default::default()
    };
    unsafe {
        SendMessageW(albero, TVM_SETITEMW, None, Some(LPARAM(&it as *const _ as isize)));
    }
}

/// Indice in VOCI della voce (lo si legge dal suo lParam).
fn indice(albero: HWND, voce: HTREEITEM) -> usize {
    use windows::Win32::UI::Controls::TVM_GETITEMW;
    let mut it = TVITEMW { mask: TVIF_PARAM | TVIF_HANDLE, hItem: voce, ..Default::default() };
    unsafe {
        SendMessageW(albero, TVM_GETITEMW, None, Some(LPARAM(&mut it as *mut _ as isize)));
    }
    it.lParam.0 as usize
}

fn percorso(albero: HWND, voce: HTREEITEM) -> String {
    let i = indice(albero, voce);
    VOCI.with(|v| v.borrow().get(i).map(|x| x.0.clone()).unwrap_or_default())
}

/// Legge le sottocartelle di una voce (una volta sola).
fn riempi(albero: HWND, voce: HTREEITEM) {
    let i = indice(albero, voce);
    let (cartella, fatto) = VOCI.with(|v| v.borrow().get(i).cloned().unwrap_or_default());
    if fatto {
        return;
    }
    // cartella non leggibile adesso (es. NAS spento): resta da leggere, si riprova alla prossima apertura
    let Ok(lettura) = std::fs::read_dir(&cartella) else { return };
    VOCI.with(|v| v.borrow_mut()[i].1 = true);
    let mut nomi: Vec<String> = lettura
        .flatten()
        .filter(|e| {
            e.metadata().is_ok_and(|m| {
                let a = m.file_attributes();
                m.is_dir() && a & (COLLEGAMENTO | SISTEMA) == 0
            })
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    nomi.sort_by_key(|n| n.to_lowercase());
    let icona = info("cartella", FILE_ATTRIBUTE_DIRECTORY.0, SHGFI_USEFILEATTRIBUTES).iIcon;
    let spunta = spuntata(albero, voce);
    OCCUPATO.with(|o| o.set(true));
    for n in &nomi {
        let p = format!("{}\\{n}", cartella.trim_end_matches('\\'));
        inserisci(albero, voce, n, icona, p, spunta);
    }
    if nomi.is_empty() {
        // niente [+] se non ci sono sottocartelle
        let it = TVITEMW { mask: TVIF_CHILDREN | TVIF_HANDLE, hItem: voce, ..Default::default() };
        unsafe {
            SendMessageW(albero, TVM_SETITEMW, None, Some(LPARAM(&it as *const _ as isize)));
        }
    }
    OCCUPATO.with(|o| o.set(false));
}

/// Crea l'albero nella finestra; `scelta` è il valore salvato nelle impostazioni.
pub fn crea(w: &Finestra, pos: (i32, i32, i32, i32), id: i32, scelta: &str) -> HWND {
    let stile = TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT | TVS_SHOWSELALWAYS | WS_TABSTOP.0 | WS_VSCROLL.0;
    let albero = w.controllo_ex(Default::default(), w!("SysTreeView32"), "", stile, pos, id, false);
    unsafe {
        // le caselle vanno aggiunte dopo la creazione (difetto noto del controllo)
        let s = GetWindowLongPtrW(albero, GWL_STYLE);
        SetWindowLongPtrW(albero, GWL_STYLE, s | TVS_CHECKBOXES as isize);
        let lista = SHGetFileInfoW(
            w!("C:\\"),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut SHFILEINFOW::default()),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX | SHGFI_SMALLICON,
        );
        // colori scuri come il resto della finestra
        SendMessageW(albero, 0x1100 + 29, None, Some(LPARAM(0x002D2D2D))); // TVM_SETBKCOLOR
        SendMessageW(albero, 0x1100 + 30, None, Some(LPARAM(0x00EBEBEB))); // TVM_SETTEXTCOLOR
        SendMessageW(albero, TVM_SETIMAGELIST, Some(WPARAM(TVSIL_NORMAL as usize)), Some(LPARAM(lista as isize)));
    }
    let tutti = scelta.trim() == "*";
    let scelti = radici(scelta);
    OCCUPATO.with(|o| o.set(true));
    for d in crate::sfondo::dischi() {
        let sfi = info(&d, 0, SHGFI_DISPLAYNAME);
        let nome = testo_di(&sfi);
        let nome = if nome.is_empty() { d.clone() } else { nome };
        let spunta = tutti || scelti.iter().any(|s| uguali(s, &d));
        inserisci(albero, TVI_ROOT, &nome, sfi.iIcon, d, spunta);
    }
    OCCUPATO.with(|o| o.set(false));
    // cartelle scelte dentro un disco: apre l'albero fino a loro e le spunta
    if !tutti {
        for s in scelti.iter().filter(|s| s.trim_end_matches('\\').len() > 2) {
            mostra(albero, s);
        }
    }
    albero
}

fn mostra(albero: HWND, cercato: &str) {
    let mut livello = radici_albero(albero);
    loop {
        let Some(v) = livello.iter().copied().find(|&v| {
            let p = percorso(albero, v);
            let p = p.trim_end_matches('\\').to_lowercase();
            let c = cercato.trim_end_matches('\\').to_lowercase();
            c == p || c.starts_with(&format!("{p}\\"))
        }) else {
            return;
        };
        if uguali(&percorso(albero, v), cercato) {
            OCCUPATO.with(|o| o.set(true));
            segna(albero, v, true);
            OCCUPATO.with(|o| o.set(false));
            unsafe {
                SendMessageW(albero, TVM_ENSUREVISIBLE, None, Some(LPARAM(v.0))); // la cartella scelta si vede
            }
            return;
        }
        riempi(albero, v);
        unsafe {
            SendMessageW(albero, TVM_EXPAND, Some(WPARAM(TVE_EXPAND.0 as usize)), Some(LPARAM(v.0)));
        }
        livello = figli(albero, v);
    }
}

fn segna_sotto(albero: HWND, voce: HTREEITEM, spunta: bool) {
    for f in figli(albero, voce) {
        segna(albero, f, spunta);
        segna_sotto(albero, f, spunta);
    }
}

/// Da chiamare con WM_NOTIFY: true se la scelta è cambiata (da salvare).
pub fn notifica(lparam: LPARAM) -> bool {
    let hdr = unsafe { &*(lparam.0 as *const NMHDR) };
    let albero = hdr.hwndFrom;
    match hdr.code {
        TVN_ITEMEXPANDINGW => {
            let nm = unsafe { &*(lparam.0 as *const NMTREEVIEWW) };
            if nm.action.0 & TVE_EXPAND.0 != 0 {
                riempi(albero, nm.itemNew.hItem);
            }
            false
        }
        TVN_ITEMCHANGEDW => {
            let nm = unsafe { std::ptr::read_unaligned(lparam.0 as *const NMTVITEMCHANGE) };
            // old senza casella = il controllo la sta solo creando, non è un clic
            if OCCUPATO.with(|o| o.get()) || nm.uStateOld & 0xF000 == 0 || (nm.uStateNew ^ nm.uStateOld) & 0xF000 == 0 {
                return false;
            }
            let voce = nm.hItem;
            let spunta = (nm.uStateNew & 0xF000) >> 12 == 2;
            OCCUPATO.with(|o| o.set(true));
            // le sottocartelle seguono la voce
            segna_sotto(albero, voce, spunta);
            // risalendo: tolta una spunta, i genitori non sono più "interi";
            // tutte le sorelle spuntate, si spunta il genitore
            let mut v = voce;
            while let Some(p) = prossima(albero, v, TVGN_PARENT) {
                let tutte = figli(albero, p).iter().all(|&f| spuntata(albero, f));
                if spuntata(albero, p) == tutte {
                    break;
                }
                segna(albero, p, tutte);
                v = p;
            }
            OCCUPATO.with(|o| o.set(false));
            true
        }
        _ => false,
    }
}

fn raccogli(albero: HWND, voce: HTREEITEM, out: &mut Vec<String>) {
    if spuntata(albero, voce) {
        out.push(percorso(albero, voce));
    } else {
        for f in figli(albero, voce) {
            raccogli(albero, f, out);
        }
    }
}

/// La scelta attuale dell'albero, nel formato delle impostazioni.
pub fn scelta(albero: HWND) -> String {
    let dischi = radici_albero(albero);
    if !dischi.is_empty() && dischi.iter().all(|&d| spuntata(albero, d)) {
        return "*".into();
    }
    let mut out = Vec::new();
    for d in dischi {
        raccogli(albero, d, &mut out);
    }
    out.join(&SEPARATORE.to_string())
}

#[cfg(test)]
mod prove {
    use super::{SEPARATORE, da_vecchio_formato, radici};

    #[test]
    fn percorsi_con_virgola_e_punto_e_virgola() {
        // un nome con "," o ";" resta un percorso solo, anche insieme a un'altra cartella
        let a = r"C:\Progetti,2026";
        let b = r"C:\Documenti;D";
        assert_eq!(radici(a), vec![a]);
        assert_eq!(radici(b), vec![b]);
        assert_eq!(radici(&format!("{a}{SEPARATORE}{b}")), vec![a, b]);
        assert!(radici("").is_empty());
        // percorsi non completi scartati
        assert_eq!(radici(&format!("2026{SEPARATORE}D{SEPARATORE}{a}")), vec![a]);
        assert_eq!(radici(r"\\nas\foto"), vec![r"\\nas\foto"]);
    }

    #[test]
    fn scelte_delle_versioni_vecchie() {
        assert_eq!(da_vecchio_formato("*"), ("*".into(), false));
        assert_eq!(da_vecchio_formato("C,D"), (r"C:\|D:\".into(), false));
        assert_eq!(da_vecchio_formato(""), ("".into(), false));
        assert_eq!(da_vecchio_formato(r"C:\Lavoro;\\nas\foto"), (r"C:\Lavoro|\\nas\foto".into(), false));
        // la virgola dentro un nome resta
        assert_eq!(da_vecchio_formato(r"C:\Progetti,2026"), (r"C:\Progetti,2026".into(), false));
        // ";D" non diventa il disco D: si scarta e si chiede di riconfermare
        assert_eq!(da_vecchio_formato(r"C:\Documenti;D"), (r"C:\Documenti".into(), true));
    }
}
