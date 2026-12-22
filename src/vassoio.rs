// Icona vicino all'orologio (tasto destro: Opzioni, Info, Chiudi) e finestra Opzioni.

use std::cell::Cell;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, CreateFontW, CreateSolidBrush, DIB_RGB_COLORS,
    HBRUSH, HDC, HFONT, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::SetWindowTheme;
use windows::Win32::UI::Controls::{ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DestroyIcon, GetCursorPos, GetDlgItem, KillTimer, SetTimer, WM_TIMER, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW, LoadImageW, SM_CXSMICON, SM_CYSMICON, GetSystemMetrics, GetWindowTextW, HICON, HMENU, ICONINFO, IDC_ARROW, LoadCursorW,
    IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MF_SEPARATOR, MF_STRING, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SendMessageW, SetForegroundWindow, SetMenuDefaultItem, SetWindowPos, SetWindowTextW, ShowWindow, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_HSCROLL, WM_LBUTTONDBLCLK, WM_NOTIFY, WM_NULL, WM_RBUTTONUP, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_EX_CLIENTEDGE, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCSTR, PCWSTR, w};

use crate::diagramma::{ANIMAZIONI, VELOCITA};
use crate::impostazioni;
use crate::temi::TEMI;
use crate::testi::t;

const MSG_ICONA: u32 = WM_APP + 10;
/// riapre la finestra Opzioni (dopo il cambio di lingua)
const MSG_RIAPRI: u32 = WM_APP + 11;
/// dal thread della mappatura: mappa pronta (wparam = numero di cartelle)
const MSG_MAPPA: u32 = WM_APP + 12;
/// dal thread della mappatura: lettura dei dischi iniziata (wparam 1) o finita (0)
const MSG_AVANZA: u32 = WM_APP + 13;
/// chiude il programma (Benvenuto annullato al primo avvio)
const MSG_ESCI: u32 = WM_APP + 14;
const TIMER_AVANZA: usize = 7;

/// finestra dell'icona, per i messaggi che arrivano da altri thread
static VASSOIO_GLOBALE: AtomicIsize = AtomicIsize::new(0);

const CMD_OPZIONI: u32 = 1;
const CMD_INFO: u32 = 2;
const CMD_CHIUDI: u32 = 3;
const CMD_VERSIONE: u32 = 4;
/// Windows: clic sull'avviso dell'icona
const NIN_BALLOONUSERCLICK: u32 = 0x0405;
/// true = l'ultimo avviso mostrato è quello della versione nuova (il clic apre la pagina)
static AVVISO_VERSIONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const ID_TEMA: i32 = 101;
const ID_TRASP_TESTO: i32 = 102;
const ID_TRASP: i32 = 103;
const ID_ACRILICO: i32 = 104;
const ID_CHIUDI: i32 = 105;
const ID_AVVIO: i32 = 106;
const ID_TASTO: i32 = 107;
const ID_LINGUA: i32 = 108;
const ID_SCALA_TESTO: i32 = 109;
const ID_SCALA: i32 = 110;
const ID_GALLEGGIA: i32 = 111;
const ID_ANIMAZIONE: i32 = 112;
const ID_VELOCITA: i32 = 113;
const ID_INTORNO: i32 = 114;
const ID_PER_CLIC: i32 = 115;
const ID_CHIUDI_DOPO: i32 = 116;
const ID_ESCLUDI: i32 = 117;
const ID_RIFAI: i32 = 118;
const ID_BENVENUTO: i32 = 119;
const ID_ALBERO: i32 = 120;
const ID_REGISTRA: i32 = 121;
const ID_CRONOLOGIA: i32 = 122;
const ID_VERSIONI: i32 = 123;
const ID_SCRITTE_TESTO: i32 = 124;
const ID_SCRITTE: i32 = 125;
/// dal gancio della tastiera: combinazione registrata (wparam)
pub(crate) const MSG_REGISTRATO: u32 = WM_APP + 30;

/// scelte per "sottocartelle a ogni clic"
const PER_CLIC: [usize; 5] = [10, 20, 30, 50, 100];

// messaggi dei controlli di Windows
pub(crate) const CB_ADDSTRING: u32 = 0x0143;
pub(crate) const CB_GETCURSEL: u32 = 0x0147;
pub(crate) const CB_SETCURSEL: u32 = 0x014E;
pub(crate) const CBN_SELCHANGE: u32 = 1;
const EN_CHANGE: u32 = 0x0300;
pub(crate) const BM_GETCHECK: u32 = 0x00F0;
pub(crate) const BM_SETCHECK: u32 = 0x00F1;
const TBM_GETPOS: u32 = 0x0400;
const TBM_SETPOS: u32 = 0x0405;
const TBM_SETRANGE: u32 = 0x0406;
const TBM_SETTICFREQ: u32 = 0x0414;
const CBS_DROPDOWNLIST: u32 = 0x0003;
pub(crate) const BS_AUTOCHECKBOX: u32 = 0x0003;
pub(crate) const BS_PUSHBUTTON: u32 = 0x0000;
const TBS_AUTOTICKS: u32 = 0x0001;
const ES_AUTOHSCROLL: u32 = 0x0080;

thread_local! {
    static VASSOIO: Cell<isize> = const { Cell::new(0) };
    static OPZIONI: Cell<isize> = const { Cell::new(0) };
    static ICONA: Cell<isize> = const { Cell::new(0) };
    static FONT: Cell<isize> = const { Cell::new(0) };
    static FONT_TITOLO: Cell<isize> = const { Cell::new(0) };
    static TASKBAR_CREATA: Cell<u32> = const { Cell::new(0) };
    /// icona di avanzamento mostrata adesso (da distruggere quando cambia) e giro dell'anello
    static AVANZA: Cell<(isize, f32)> = const { Cell::new((0, 0.0)) };
}

fn hwnd_da(v: isize) -> HWND {
    HWND(v as *mut _)
}

/// Disegna l'icona: anello blu al centro e tre pallini colorati collegati.
fn crea_icona() -> HICON {
    const N: usize = 32;
    let mut px = vec![0u32; N * N]; // BGRA
    let mut metti = |x: f32, y: f32, cov: f32, (r, g, b): (u8, u8, u8)| {
        let (xi, yi) = (x as usize, y as usize);
        if xi >= N || yi >= N || cov <= 0.0 {
            return;
        }
        let i = yi * N + xi;
        let a_vecchia = ((px[i] >> 24) & 0xff) as f32 / 255.0;
        let a = cov.min(1.0).max(a_vecchia);
        px[i] = ((a * 255.0) as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
    };
    let pallini = [
        (26.0, 7.0, (0xb3, 0x73, 0xff)),
        (27.0, 25.0, (0x1a, 0xd9, 0xb8)),
        (5.0, 24.0, (0xff, 0x94, 0x1f)),
    ];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // linee dal centro ai pallini
            for &(bx, by, col) in &pallini {
                let (dx, dy) = (bx - 16.0, by - 16.0);
                let l2 = dx * dx + dy * dy;
                let t = (((fx - 16.0) * dx + (fy - 16.0) * dy) / l2).clamp(0.0, 1.0);
                let d = ((fx - 16.0 - t * dx).powi(2) + (fy - 16.0 - t * dy).powi(2)).sqrt();
                if t > 0.3 {
                    metti(fx, fy, (1.6 - d).min(0.8), col);
                }
            }
            // pallini
            for &(bx, by, col) in &pallini {
                let d = ((fx - bx).powi(2) + (fy - by).powi(2)).sqrt();
                metti(fx, fy, 4.0 - d, col);
            }
            // anello centrale
            let d = ((fx - 16.0).powi(2) + (fy - 16.0).powi(2)).sqrt();
            metti(fx, fy, 1.7 - (d - 8.0).abs(), (0x40, 0x94, 0xff));
            if d < 7.0 {
                metti(fx, fy, (7.0 - d).min(1.0), (0x05, 0x07, 0x0c));
            }
        }
    }
    icona_da_pixel(&px, N)
}

/// Icona da pixel BGRA (n x n).
fn icona_da_pixel(px: &[u32], n: usize) -> HICON {
    let n_ = n;
    unsafe {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: n_ as i32,
                biHeight: -(n_ as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(colore) = CreateDIBSection(None::<HDC>, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return HICON::default();
        };
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, n_ * n_);
        let maschera = CreateBitmap(n_ as i32, n_ as i32, 1, 1, Some(vec![0u8; n_ * n_.div_ceil(16) * 2].as_ptr() as *const _));
        let ii = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: maschera, hbmColor: colore };
        CreateIconIndirect(&ii).unwrap_or_default()
    }
}

// ---------- icona di avanzamento mentre si leggono i dischi ----------

/// Anello che si riempie (`frazione` 0..1) o, se il totale non si sa, un arco che gira.
fn icona_avanzamento(frazione: Option<f32>, giro: f32) -> HICON {
    let n = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as usize;
    icona_da_pixel(&pixel_avanzamento(n, frazione, giro), n)
}

fn pixel_avanzamento(n: usize, frazione: Option<f32>, giro: f32) -> Vec<u32> {
    use std::f32::consts::TAU;
    let c = n as f32 / 2.0;
    let (r_anello, spessore) = (n as f32 * 0.36, n as f32 * 0.15);
    let mut px = vec![0u32; n * n];
    let colore = |(r, g, b): (u8, u8, u8), a: f32| ((a.clamp(0.0, 1.0) * 255.0) as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (dx * dx + dy * dy).sqrt();
            // fondo scuro rotondo
            let mut p = colore((0x0d, 0x11, 0x17), c - d + 0.5);
            // anello: grigio dove manca, blu dove è fatto
            let su_anello = spessore / 2.0 - (d - r_anello).abs() + 0.5;
            if su_anello > 0.0 {
                let angolo = (dx.atan2(-dy) + TAU) % TAU; // da mezzogiorno, in senso orario
                let pieno = match frazione {
                    Some(f) => angolo <= f * TAU,
                    None => (angolo - giro).rem_euclid(TAU) < TAU * 0.28,
                };
                let col = if pieno { (0x40, 0x94, 0xff) } else { (0x3a, 0x3f, 0x4b) };
                let a = su_anello.min(1.0);
                // sopra il fondo (che è opaco lì)
                let mix = |f: u8, s: u8| (f as f32 * a + s as f32 * (1.0 - a)) as u8;
                p = colore((mix(col.0, 0x0d), mix(col.1, 0x11), mix(col.2, 0x17)), 1.0);
            }
            px[y * n + x] = p;
        }
    }
    px
}

#[cfg(test)]
mod prove {
    /// Salva l'icona di avanzamento ingrandita in un .bmp (cartella temporanea) per guardarla.
    #[test]
    fn disegna_avanzamento() {
        let n = 24;
        let viste = [Some(0.0), Some(0.3), Some(0.75), None];
        let (z, l) = (8usize, 24 * 8 * 4 + 30);
        let h = n * z;
        let mut img = vec![0x00303030u32; l * h];
        for (k, f) in viste.iter().enumerate() {
            let px = super::pixel_avanzamento(n, *f, 1.0);
            for y in 0..h {
                for x in 0..n * z {
                    let p = px[(y / z) * n + x / z];
                    let a = (p >> 24) as f32 / 255.0;
                    let mix = |s: u32| ((((p >> s) & 0xff) as f32) * a + 48.0 * (1.0 - a)) as u32;
                    img[y * l + k * (n * z + 10) + x] = mix(16) << 16 | mix(8) << 8 | mix(0);
                }
            }
        }
        let mut b = Vec::new();
        let dati = (l * h * 4) as u32;
        b.extend(b"BM");
        b.extend((54 + dati).to_le_bytes());
        b.extend([0u8; 4]);
        b.extend(54u32.to_le_bytes());
        b.extend(40u32.to_le_bytes());
        b.extend((l as i32).to_le_bytes());
        b.extend((-(h as i32)).to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(32u16.to_le_bytes());
        b.extend([0u8; 24]);
        for p in img {
            b.extend(p.to_le_bytes());
        }
        std::fs::write(std::env::temp_dir().join("folder_explorer_avanzamento.bmp"), b).unwrap();
    }
}

fn migliaia(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Chiamata dal thread della mappatura: lettura iniziata o finita.
pub fn avanzamento(acceso: bool) {
    let v = VASSOIO_GLOBALE.load(Ordering::SeqCst);
    if v != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd_da(v)), MSG_AVANZA, WPARAM(acceso as usize), LPARAM(0));
        }
    }
}

/// Ridisegna l'icona di avanzamento e la scritta (ogni 120 ms durante la lettura).
fn passo_avanzamento(hwnd: HWND) {
    use crate::sfondo::{ATTESE, DISCO, TROVATE};
    let (trovate, attese) = (TROVATE.load(Ordering::Relaxed), ATTESE.load(Ordering::Relaxed));
    let frazione = (attese > 0).then(|| (trovate as f32 / attese as f32).min(0.99));
    let (vecchia, giro) = AVANZA.with(|a| a.get());
    let giro = (giro + 0.45) % std::f32::consts::TAU;
    let icona = icona_avanzamento(frazione, giro);
    let disco = DISCO.lock().map(|d| d.clone()).unwrap_or_default();
    let testo = match frazione {
        Some(f) => format!("Folder Explorer — {} {disco}  {:.0}%", t("sto leggendo", "reading"), f * 100.0),
        None => format!("Folder Explorer — {} {disco}  {} {}", t("sto leggendo", "reading"), migliaia(trovate), t("cartelle", "folders")),
    };
    let mut nid = dati_icona(hwnd);
    nid.uFlags = NIF_ICON | NIF_TIP;
    nid.hIcon = icona;
    let tip: Vec<u16> = testo.encode_utf16().take(127).collect();
    nid.szTip = [0; 128];
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        if vecchia != 0 {
            let _ = DestroyIcon(HICON(vecchia as *mut _));
        }
    }
    AVANZA.with(|a| a.set((icona.0 as isize, giro)));
}

/// Fine della lettura: torna l'icona normale.
fn fine_avanzamento(hwnd: HWND) {
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_AVANZA);
        let _ = Shell_NotifyIconW(NIM_MODIFY, &dati_icona(hwnd));
    }
    let (vecchia, _) = AVANZA.with(|a| a.replace((0, 0.0)));
    if vecchia != 0 {
        unsafe {
            let _ = DestroyIcon(HICON(vecchia as *mut _));
        }
    }
}

fn dati_icona(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: MSG_ICONA,
        hIcon: HICON(ICONA.with(|i| i.get()) as *mut _),
        ..Default::default()
    };
    let suggerimento: Vec<u16> =
        format!("Folder Explorer — {} + {}", crate::tasti::nome(), t("lettera", "letter")).encode_utf16().take(127).collect();
    nid.szTip[..suggerimento.len()].copy_from_slice(&suggerimento);
    nid
}

fn aggiungi_icona(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &dati_icona(hwnd));
    }
}

/// Aggiorna la scritta che compare passando col mouse sull'icona.
pub(crate) fn aggiorna_suggerimento() {
    let v = VASSOIO.with(|x| x.get());
    if v != 0 {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &dati_icona(hwnd_da(v)));
        }
    }
}

/// Fumetto vicino all'orologio.
pub(crate) fn fumetto(titolo: &str, testo: &str) {
    AVVISO_VERSIONE.store(false, Ordering::SeqCst);
    let v = VASSOIO_GLOBALE.load(Ordering::SeqCst);
    if v == 0 {
        return;
    }
    let mut nid = dati_icona(hwnd_da(v));
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    let titolo: Vec<u16> = titolo.encode_utf16().take(63).collect();
    let testo: Vec<u16> = testo.encode_utf16().take(255).collect();
    nid.szInfoTitle[..titolo.len()].copy_from_slice(&titolo);
    nid.szInfo[..testo.len()].copy_from_slice(&testo);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

/// Chiamata dal thread della mappatura quando i dischi sono stati letti.
pub fn mappa_pronta(cartelle: usize) {
    let v = VASSOIO_GLOBALE.load(Ordering::SeqCst);
    if v != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd_da(v)), MSG_MAPPA, WPARAM(cartelle), LPARAM(0));
        }
    }
}

/// C'è una versione nuova: avviso con clic che porta alla pagina per scaricarla.
pub fn avviso_versione(versione: &str) {
    fumetto(
        &if crate::testi::inglese() { format!("Folder Explorer {versione} is available") } else { format!("È uscito Folder Explorer {versione}") },
        t("Clic qui per scaricarlo (tasto destro sull'icona → Scarica).", "Click here to download it (right-click the icon → Download)."),
    );
    AVVISO_VERSIONE.store(true, Ordering::SeqCst);
}

fn apri_pagina_versione() {
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(crate::aggiorna::PAGINA), PCWSTR::null(), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    }
}

/// Chiude Folder Explorer (da qualsiasi finestra).
pub fn chiudi_programma() {
    let v = VASSOIO_GLOBALE.load(Ordering::SeqCst);
    unsafe {
        if v != 0 {
            let _ = PostMessageW(Some(hwnd_da(v)), MSG_ESCI, WPARAM(0), LPARAM(0));
        } else {
            PostQuitMessage(0);
        }
    }
}

fn togli_icona(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &dati_icona(hwnd));
    }
}

fn menu(hwnd: HWND) {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(m, MF_STRING, CMD_OPZIONI as usize, &HSTRING::from(t("Opzioni…", "Options…")));
        let _ = AppendMenuW(m, MF_STRING, CMD_INFO as usize, &HSTRING::from(t("Info", "About")));
        if let Some(v) = crate::aggiorna::NUOVA.lock().ok().and_then(|n| n.clone()) {
            let voce = if crate::testi::inglese() { format!("Download version {v}…") } else { format!("Scarica la versione {v}…") };
            let _ = AppendMenuW(m, MF_STRING, CMD_VERSIONE as usize, &HSTRING::from(voce));
        }
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            m,
            MF_STRING,
            CMD_CHIUDI as usize,
            &HSTRING::from(t("Chiudi Folder Explorer", "Quit Folder Explorer")),
        );
        let _ = SetMenuDefaultItem(m, CMD_OPZIONI, 0);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        // senza questo il menu non si chiude cliccando altrove
        let _ = SetForegroundWindow(hwnd);
        let scelta = TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, Some(0), hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        match scelta.0 as u32 {
            CMD_OPZIONI => apri_opzioni(),
            CMD_INFO => info(hwnd),
            CMD_VERSIONE => apri_pagina_versione(),
            CMD_CHIUDI => {
                togli_icona(hwnd);
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

fn info(hwnd: HWND) {
    let tasto = crate::tasti::nome();
    let testo = if crate::testi::inglese() {
        format!(
            "Folder Explorer {}\n\n\
             Hold {tasto} and press a letter: a map of the folders starting with that letter \
             appears, the one you use most in the centre.\n\n\
             Click: open or close the subfolders\n\
             Double-click: open the folder in File Explorer\n\
             Drag: move a node\n\
             Release {tasto}: close the map\n\
             Shift + Caps Lock: normal Caps Lock\n\
             The key can be changed in Options.\n\n\
             Data and settings in:\n{}",
            env!("CARGO_PKG_VERSION"),
            crate::cartella_dati().display()
        )
    } else {
        format!(
            "Folder Explorer {}\n\n\
             Tieni premuto {tasto} e premi una lettera: compare la mappa delle cartelle \
             che iniziano con quella lettera, la più usata al centro.\n\n\
             Clic: apre o chiude le sottocartelle\n\
             Doppio clic: apre la cartella in Esplora risorse\n\
             Trascina: sposta un nodo\n\
             Lascia {tasto}: chiude la mappa\n\
             Shift + Bloc Maiusc: maiuscolo normale\n\
             Il tasto si cambia nelle Opzioni.\n\n\
             Dati e impostazioni in:\n{}",
            env!("CARGO_PKG_VERSION"),
            crate::cartella_dati().display()
        )
    };
    unsafe {
        MessageBoxW(Some(hwnd), &HSTRING::from(testo), w!("Folder Explorer"), MB_OK | MB_ICONINFORMATION);
    }
}

unsafe extern "system" fn proc_vassoio(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == MSG_ICONA {
        match (lparam.0 & 0xffff) as u32 {
            WM_RBUTTONUP => menu(hwnd),
            WM_LBUTTONDBLCLK => apri_opzioni(),
            NIN_BALLOONUSERCLICK if AVVISO_VERSIONE.load(Ordering::SeqCst) => apri_pagina_versione(),
            _ => {}
        }
        return LRESULT(0);
    }
    if msg == MSG_MAPPA {
        let n = wparam.0;
        let tasto = crate::tasti::nome();
        fumetto(
            t("Mappa pronta", "Map ready"),
            &if crate::testi::inglese() {
                format!("{n} folders found. Hold {tasto} and press a letter.")
            } else {
                format!("{n} cartelle trovate. Tieni premuto {tasto} e premi una lettera.")
            },
        );
        return LRESULT(0);
    }
    if msg == MSG_ESCI {
        togli_icona(hwnd);
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    if msg == MSG_AVANZA {
        if wparam.0 == 1 {
            unsafe { SetTimer(Some(hwnd), TIMER_AVANZA, 120, None) };
            passo_avanzamento(hwnd);
        } else {
            fine_avanzamento(hwnd);
        }
        return LRESULT(0);
    }
    if msg == WM_TIMER && wparam.0 == TIMER_AVANZA {
        if crate::sfondo::IN_CORSO.load(Ordering::SeqCst) {
            passo_avanzamento(hwnd);
        } else {
            fine_avanzamento(hwnd);
        }
        return LRESULT(0);
    }
    if msg == MSG_RIAPRI {
        let o = OPZIONI.with(|o| o.get());
        if o != 0 {
            unsafe {
                let _ = DestroyWindow(hwnd_da(o));
            }
        }
        apri_opzioni();
        return LRESULT(0);
    }
    if msg != 0 && msg == TASKBAR_CREATA.with(|t| t.get()) {
        aggiungi_icona(hwnd); // Esplora risorse riavviato: l'icona va rimessa
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

// ---------- finestra Opzioni ----------

fn scritta_trasparenza(v: u32) -> String {
    format!("{}: {v}%", t("Trasparenza dello sfondo", "Background transparency"))
}

fn scritta_scala(v: u32) -> String {
    format!("{}: {v}%", t("Grandezza dei nodi", "Size of the nodes"))
}

fn scritta_scritte(v: u32) -> String {
    format!("{}: {v}%", t("Grandezza delle scritte", "Size of the text"))
}

pub(crate) struct Finestra {
    pub f: HWND,
    pub k: f32,
}

impl Finestra {
    pub(crate) fn controllo(&self, classe: PCWSTR, testo: &str, stile: u32, (x, y, l, h): (i32, i32, i32, i32), id: i32) -> HWND {
        self.controllo_ex(WINDOW_EX_STYLE(0), classe, testo, stile, (x, y, l, h), id, false)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn controllo_ex(
        &self,
        ex: WINDOW_EX_STYLE,
        classe: PCWSTR,
        testo: &str,
        stile: u32,
        (x, y, l, h): (i32, i32, i32, i32),
        id: i32,
        titolo: bool,
    ) -> HWND {
        let k = self.k;
        unsafe {
            let c = CreateWindowExW(
                ex,
                classe,
                &HSTRING::from(testo),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(stile),
                (x as f32 * k) as i32,
                (y as f32 * k) as i32,
                (l as f32 * k) as i32,
                (h as f32 * k) as i32,
                Some(self.f),
                Some(HMENU(id as isize as *mut _)),
                GetModuleHandleW(None).ok().map(|m| m.into()),
                None,
            )
            .unwrap_or_default();
            let font = if titolo { &FONT_TITOLO } else { &FONT };
            SendMessageW(c, WM_SETFONT, Some(WPARAM(font.with(|f| f.get()) as usize)), Some(LPARAM(1)));
            // tema scuro di Windows per i controlli che lo hanno
            let tema = match classe.to_string().unwrap_or_default().as_str() {
                "BUTTON" | "SysTreeView32" => Some(w!("DarkMode_Explorer")),
                "COMBOBOX" | "EDIT" => Some(w!("DarkMode_CFD")),
                _ => None,
            };
            if let Some(tema) = tema {
                let _ = SetWindowTheme(c, tema, PCWSTR::null());
            }
            c
        }
    }

    pub(crate) fn scritta(&self, testo: &str, pos: (i32, i32, i32, i32)) {
        self.controllo(w!("STATIC"), testo, 0, pos, 0);
    }

    pub(crate) fn titolo(&self, testo: &str, pos: (i32, i32, i32, i32)) {
        self.controllo_ex(WINDOW_EX_STYLE(0), w!("STATIC"), testo, 0, pos, 0, true);
    }

    pub(crate) fn elenco(&self, voci: &[String], scelta: usize, (x, y, l): (i32, i32, i32), id: i32) {
        let c = self.controllo(w!("COMBOBOX"), "", CBS_DROPDOWNLIST | WS_VSCROLL.0 | WS_TABSTOP.0, (x, y, l, 320), id);
        unsafe {
            for v in voci {
                SendMessageW(c, CB_ADDSTRING, Some(WPARAM(0)), Some(LPARAM(HSTRING::from(v.as_str()).as_ptr() as isize)));
            }
            SendMessageW(c, CB_SETCURSEL, Some(WPARAM(scelta)), Some(LPARAM(0)));
        }
    }

    pub(crate) fn casella(&self, testo: &str, acceso: bool, pos: (i32, i32, i32, i32), id: i32) {
        // la scritta a parte: le caselle a spunta di Windows la disegnano sempre nera
        let (x, y, l, h) = pos;
        let c = self.controllo(w!("BUTTON"), "", BS_AUTOCHECKBOX | WS_TABSTOP.0, (x, y, 20, h), id);
        const SS_NOTIFY: u32 = 0x0100;
        const SS_CENTERIMAGE: u32 = 0x0200;
        self.controllo(w!("STATIC"), testo, SS_NOTIFY | SS_CENTERIMAGE, (x + 22, y, l - 22, h), id + ETICHETTA);
        unsafe {
            SendMessageW(c, BM_SETCHECK, Some(WPARAM(acceso as usize)), Some(LPARAM(0)));
        }
    }

    fn barra(&self, da: u32, a: u32, passo: u32, valore: u32, pos: (i32, i32, i32, i32), id: i32) {
        let b = self.controllo(w!("msctls_trackbar32"), "", TBS_AUTOTICKS | WS_TABSTOP.0, pos, id);
        unsafe {
            SendMessageW(b, TBM_SETRANGE, Some(WPARAM(1)), Some(LPARAM(((a << 16) | da) as isize)));
            SendMessageW(b, TBM_SETTICFREQ, Some(WPARAM(passo as usize)), Some(LPARAM(0)));
            SendMessageW(b, TBM_SETPOS, Some(WPARAM(1)), Some(LPARAM(valore as isize)));
        }
    }
}

/// Crea i caratteri delle finestre (una volta sola).
pub(crate) fn prepara_font(k: f32) {
    if FONT.with(|f| f.get()) == 0 {
        FONT.with(|x| x.set(crea_font(k, 400)));
        FONT_TITOLO.with(|x| x.set(crea_font(k, 600)));
    }
}

// ---------- tema scuro delle finestre ----------

const FONDO: u32 = 0x00202020; // colori come COLORREF (0x00BBGGRR)
const CAMPO: u32 = 0x002D2D2D;
const TESTO: u32 = 0x00EBEBEB;
/// le scritte delle caselle a spunta hanno id = casella + questo
const ETICHETTA: i32 = 5000;

thread_local! {
    static PENNELLI: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
}

/// (fondo della finestra, fondo dei campi)
fn pennelli() -> (HBRUSH, HBRUSH) {
    let (mut a, mut b) = PENNELLI.with(|p| p.get());
    if a == 0 {
        unsafe {
            a = CreateSolidBrush(COLORREF(FONDO)).0 as isize;
            b = CreateSolidBrush(COLORREF(CAMPO)).0 as isize;
        }
        PENNELLI.with(|p| p.set((a, b)));
    }
    (HBRUSH(a as *mut _), HBRUSH(b as *mut _))
}

pub(crate) fn pennello_fondo() -> HBRUSH {
    pennelli().0
}

/// Menu e barre di scorrimento scuri per tutto il programma (funzioni non documentate di uxtheme).
fn modo_scuro_programma() {
    unsafe {
        let Ok(ux) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        // 135 = SetPreferredAppMode(2 = sempre scuro), 136 = FlushMenuThemes
        if let Some(f) = GetProcAddress(ux, PCSTR(135 as *const u8)) {
            let imposta: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            imposta(2);
        }
        if let Some(f) = GetProcAddress(ux, PCSTR(136 as *const u8)) {
            let aggiorna: extern "system" fn() = std::mem::transmute(f);
            aggiorna();
        }
    }
}

/// Barra del titolo scura.
pub(crate) fn titolo_scuro(f: HWND) {
    let si: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(f, DWMWA_USE_IMMERSIVE_DARK_MODE, &si as *const i32 as *const _, 4);
    }
}

/// Colori di scritte, campi ed elenchi (WM_CTLCOLOR...); None se il messaggio è un altro.
pub(crate) fn colori(msg: u32, wparam: WPARAM) -> Option<LRESULT> {
    const WM_CTLCOLOREDIT: u32 = 0x0133;
    const WM_CTLCOLORLISTBOX: u32 = 0x0134;
    let dc = HDC(wparam.0 as *mut _);
    let (fondo, campo) = pennelli();
    unsafe {
        match msg {
            WM_CTLCOLORSTATIC => {
                SetTextColor(dc, COLORREF(TESTO));
                SetBkColor(dc, COLORREF(FONDO));
                SetBkMode(dc, TRANSPARENT);
                Some(LRESULT(fondo.0 as isize))
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                SetTextColor(dc, COLORREF(TESTO));
                SetBkColor(dc, COLORREF(CAMPO));
                Some(LRESULT(campo.0 as isize))
            }
            _ => None,
        }
    }
}

/// Clic sulla scritta di una casella a spunta: la spunta cambia come cliccando la casella.
pub(crate) fn etichetta_cliccata(hwnd: HWND, id: i32, evento: u32) -> bool {
    if id <= ETICHETTA || evento != 0 {
        return false;
    }
    unsafe {
        if let Ok(c) = GetDlgItem(Some(hwnd), id - ETICHETTA) {
            SendMessageW(c, 0x00F5, None, None); // BM_CLICK
        }
    }
    true
}

// ---------- casella del tasto + pulsante Registra (Opzioni e Benvenuto) ----------

const EN_KILLFOCUS: u32 = 0x0200;

fn testo_registra() -> &'static str {
    t("● Registra", "● Record")
}

/// Casella con il nome del tasto (si può scrivere) e pulsante "Registra" accanto.
pub(crate) fn campo_tasto(w: &Finestra, (x, y, l): (i32, i32, i32), id_testo: i32, id_registra: i32) {
    w.controllo_ex(
        WS_EX_CLIENTEDGE,
        w!("EDIT"),
        &crate::tasti::nome(),
        ES_AUTOHSCROLL | WS_TABSTOP.0 | WS_BORDER.0,
        (x, y, l - 132, 26),
        id_testo,
        false,
    );
    w.controllo(w!("BUTTON"), testo_registra(), BS_PUSHBUTTON | WS_TABSTOP.0, (x + l - 124, y - 2, 124, 30), id_registra);
}

fn scrivi(hwnd: HWND, id: i32, testo: &str) {
    unsafe {
        if let Ok(c) = GetDlgItem(Some(hwnd), id) {
            let _ = SetWindowTextW(c, &HSTRING::from(testo));
        }
    }
}

fn applica_tasto(hwnd: HWND, c: u32, id_testo: i32) {
    match crate::tasti::controlla(c) {
        Ok(()) => {
            impostazioni::cambia(|imp| imp.tasto = c);
            crate::tasti::imposta(c);
            aggiorna_suggerimento();
        }
        Err(motivo) => unsafe {
            MessageBoxW(Some(hwnd), &HSTRING::from(motivo), w!("Folder Explorer"), MB_OK | MB_ICONINFORMATION);
        },
    }
    scrivi(hwnd, id_testo, &crate::tasti::nome());
}

/// WM_COMMAND della casella o del pulsante; true se era uno dei due.
pub(crate) fn comando_tasto(hwnd: HWND, id: i32, evento: u32, id_testo: i32, id_registra: i32) -> bool {
    if id == id_registra {
        scrivi(hwnd, id_registra, t("Premi i tasti…", "Press the keys…"));
        scrivi(hwnd, id_testo, t("(premi e lascia; Esc annulla)", "(press and release; Esc cancels)"));
        crate::tasti::registra(hwnd, MSG_REGISTRATO);
        return true;
    }
    if id == id_testo {
        if evento == EN_KILLFOCUS {
            let mut buf = [0u16; 128];
            let n = unsafe { GetDlgItem(Some(hwnd), id_testo).map(|c| GetWindowTextW(c, &mut buf)).unwrap_or(0) } as usize;
            let testo = String::from_utf16_lossy(&buf[..n]);
            if testo.trim().starts_with('(') || testo == crate::tasti::nome() {
                return true; // registrazione in corso o niente di cambiato
            }
            match crate::tasti::da_testo(&testo) {
                Some(c) => applica_tasto(hwnd, c, id_testo),
                None => {
                    unsafe {
                        MessageBoxW(
                            Some(hwnd),
                            &HSTRING::from(t(
                                "Tasto non riconosciuto. Esempi: Bloc Maiusc, Ctrl + Alt, F13, AltGr. Oppure usa «Registra».",
                                "Key not recognised. Examples: Caps Lock, Ctrl + Alt, F13, AltGr. Or use \"Record\".",
                            )),
                            w!("Folder Explorer"),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    }
                    scrivi(hwnd, id_testo, &crate::tasti::nome());
                }
            }
        }
        return true;
    }
    false
}

/// MSG_REGISTRATO: fine della registrazione (wparam = combinazione, 0 = annullata).
pub(crate) fn tasto_registrato(hwnd: HWND, wparam: WPARAM, id_testo: i32, id_registra: i32) {
    scrivi(hwnd, id_registra, testo_registra());
    let c = wparam.0 as u32;
    if c == 0 {
        scrivi(hwnd, id_testo, &crate::tasti::nome());
    } else {
        applica_tasto(hwnd, c, id_testo);
    }
}

fn crea_font(k: f32, peso: i32) -> isize {
    unsafe {
        let font: HFONT = CreateFontW(
            -(15.0 * k) as i32,
            0,
            0,
            0,
            peso,
            0,
            0,
            0,
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            0,
            w!("Segoe UI"),
        );
        font.0 as isize
    }
}

fn apri_opzioni() {
    unsafe {
        let gia = OPZIONI.with(|o| o.get());
        if gia != 0 {
            let _ = ShowWindow(hwnd_da(gia), SW_SHOW);
            let _ = SetForegroundWindow(hwnd_da(gia));
            return;
        }
        let k = GetDpiForSystem() as f32 / 96.0;
        // riquadro con l'albero dei dischi
        let alto_dischi = 40 + 170;
        let sotto = 434 + alto_dischi + 12; // dove riprende il resto
        let (l, h) = ((820.0 * k) as i32, ((sotto + 126) as f32 * k) as i32);
        let x = (GetSystemMetrics(SM_CXSCREEN) - l) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let Ok(f) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("FolderExplorerOpzioni"),
            &HSTRING::from(t("Folder Explorer — Opzioni", "Folder Explorer — Options")),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            l,
            h,
            None,
            None,
            GetModuleHandleW(None).ok().map(|m| m.into()),
            None,
        ) else {
            return;
        };
        OPZIONI.with(|o| o.set(f.0 as isize));
        titolo_scuro(f);
        prepara_font(k);
        let imp = impostazioni::leggi();
        let w = Finestra { f, k };
        let en = crate::testi::inglese();

        // ----- colonna sinistra: aspetto -----
        let (x1, l1) = (24, 370);
        w.titolo(t("Aspetto", "Appearance"), (x1, 16, l1, 22));
        w.scritta(t("Tema", "Theme"), (x1, 48, l1, 20));
        let temi: Vec<String> = TEMI.iter().map(|t| t.nome().to_string()).collect();
        w.elenco(&temi, imp.tema, (x1, 70, l1), ID_TEMA);
        w.controllo(w!("STATIC"), &scritta_trasparenza(imp.trasparenza), 0, (x1, 112, l1, 20), ID_TRASP_TESTO);
        w.barra(0, 100, 10, imp.trasparenza, (x1 - 6, 134, l1 + 12, 32), ID_TRASP);
        w.casella(t("Sfondo acrilico (sfocato)", "Acrylic background (blurred)"), imp.acrilico, (x1, 168, l1, 24), ID_ACRILICO);
        w.controllo(w!("STATIC"), &scritta_scala(imp.scala), 0, (x1, 198, l1, 20), ID_SCALA_TESTO);
        w.barra(70, 200, 10, imp.scala, (x1 - 6, 218, l1 + 12, 30), ID_SCALA);
        w.controllo(w!("STATIC"), &scritta_scritte(imp.scala_testo), 0, (x1, 252, l1, 20), ID_SCRITTE_TESTO);
        w.barra(70, 150, 10, imp.scala_testo, (x1 - 6, 272, l1 + 12, 30), ID_SCRITTE);
        let mezza = (l1 - 10) / 2;
        w.scritta(t("Animazione", "Animation"), (x1, 308, mezza, 20));
        let anim: Vec<String> = ANIMAZIONI.iter().map(|a| if en { a.1 } else { a.0 }.to_string()).collect();
        w.elenco(&anim, imp.animazione, (x1, 330, mezza), ID_ANIMAZIONE);
        w.scritta(t("Velocità", "Speed"), (x1 + mezza + 10, 308, mezza, 20));
        let vel: Vec<String> = VELOCITA.iter().map(|v| if en { v.1 } else { v.0 }.to_string()).collect();
        w.elenco(&vel, imp.velocita, (x1 + mezza + 10, 330, mezza), ID_VELOCITA);
        w.casella(t("Nodi che galleggiano piano", "Gently floating nodes"), imp.galleggia, (x1, 372, l1, 24), ID_GALLEGGIA);

        // ----- colonna destra: comportamento -----
        let (x2, l2) = (420, 370);
        w.titolo(t("Comportamento", "Behaviour"), (x2, 16, l2, 22));
        w.scritta(t("Tasto da tenere premuto (+ una lettera)", "Key to hold down (+ a letter)"), (x2, 48, l2, 20));
        campo_tasto(&w, (x2, 70, l2), ID_TASTO, ID_REGISTRA);
        w.scritta(t("Lingua", "Language"), (x2, 112, l2, 20));
        w.elenco(&["Italiano".to_string(), "English".to_string()], en as usize, (x2, 134, l2), ID_LINGUA);
        w.scritta(t("Cartelle intorno alle lettere", "Folders around the letters"), (x2, 176, l2, 20));
        let numeri: Vec<String> = (0..=10).map(|n| n.to_string()).collect();
        w.elenco(&numeri, imp.intorno, (x2, 198, l2), ID_INTORNO);
        w.scritta(t("Sottocartelle mostrate a ogni clic", "Subfolders shown per click"), (x2, 240, l2, 20));
        let per_clic: Vec<String> = PER_CLIC.iter().map(|n| n.to_string()).collect();
        let scelto = PER_CLIC.iter().position(|&n| n == imp.per_clic).unwrap_or(1);
        w.elenco(&per_clic, scelto, (x2, 262, l2), ID_PER_CLIC);
        w.casella(
            t("Chiudi la mappa dopo aver aperto una cartella", "Close the map after opening a folder"),
            imp.chiudi_dopo,
            (x2, 304, l2, 24),
            ID_CHIUDI_DOPO,
        );
        w.casella(t("Avvia con Windows", "Start with Windows"), crate::sfondo::avvio_automatico(), (x2, 330, l2, 24), ID_AVVIO);
        w.casella(
            t("Avvisami delle versioni nuove (chiede a GitHub)", "Tell me about new versions (asks GitHub)"),
            imp.versioni,
            (x2, 356, l2, 24),
            ID_VERSIONI,
        );
        w.controllo(w!("BUTTON"), t("Rifai la mappa adesso", "Rebuild the map now"), BS_PUSHBUTTON | WS_TABSTOP.0, (x2, 390, 180, 30), ID_RIFAI);
        w.controllo(
            w!("BUTTON"),
            t("Configurazione iniziale…", "Initial setup…"),
            BS_PUSHBUTTON | WS_TABSTOP.0,
            (x2 + 190, 390, 180, 30),
            ID_BENVENUTO,
        );

        // ----- dischi da mappare -----
        w.titolo(t("Dischi e cartelle da mappare", "Drives and folders to map"), (x1, 430, 360, 22));
        w.scritta(
            t("ognuna con le sue sottocartelle; [+] per aprire", "each with its subfolders; [+] to open"),
            (x1 + 230, 432, 536, 20),
        );
        crate::albero::crea(&w, (x1, 458, 766, 170), ID_ALBERO, &imp.dischi);
        let y0 = sotto - 434; // spostamento della parte sotto

        // ----- sotto, a tutta larghezza -----
        w.scritta(
            t(
                "Non mostrare le cartelle il cui percorso contiene (separa con ;)",
                "Hide folders whose path contains (separate with ;)",
            ),
            (x1, 434 + y0, 766, 20),
        );
        w.controllo_ex(
            WS_EX_CLIENTEDGE,
            w!("EDIT"),
            &imp.escludi,
            ES_AUTOHSCROLL | WS_TABSTOP.0 | WS_BORDER.0,
            (x1, 456 + y0, 766, 26),
            ID_ESCLUDI,
            false,
        );
        w.scritta(
            t(
                "Le modifiche valgono subito e restano salvate.",
                "Changes apply at once and are saved.",
            ),
            (x1, 492 + y0, 440, 20),
        );
        w.controllo(
            w!("BUTTON"),
            t("Cancella la cronologia", "Clear history"),
            BS_PUSHBUTTON | WS_TABSTOP.0,
            (480, 486 + y0, 200, 32),
            ID_CRONOLOGIA,
        );
        w.controllo(w!("BUTTON"), t("Chiudi", "Close"), BS_PUSHBUTTON | WS_TABSTOP.0, (690, 486 + y0, 100, 32), ID_CHIUDI);

        // SetWindowPos invece di ShowWindow: non dipende da come è stato avviato il programma
        let _ = SetWindowPos(f, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(f);
    }
}

fn scelta(ctl: HWND) -> Option<usize> {
    let i = unsafe { SendMessageW(ctl, CB_GETCURSEL, None, None).0 };
    usize::try_from(i).ok()
}

fn spuntata(ctl: HWND) -> bool {
    unsafe { SendMessageW(ctl, BM_GETCHECK, None, None).0 == 1 }
}

unsafe extern "system" fn proc_opzioni(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND => {
                let (id, evento) = ((wparam.0 & 0xffff) as i32, ((wparam.0 >> 16) & 0xffff) as u32);
                let ctl = HWND(lparam.0 as *mut _);
                let cambiato = evento == CBN_SELCHANGE;
                match id {
                    ID_TEMA if cambiato => {
                        if let Some(i) = scelta(ctl) {
                            impostazioni::cambia(|imp| imp.tema = i);
                        }
                    }
                    _ if etichetta_cliccata(hwnd, id, evento) => {}
                    _ if comando_tasto(hwnd, id, evento, ID_TASTO, ID_REGISTRA) => {}
                    ID_LINGUA if cambiato => {
                        let inglese = scelta(ctl) == Some(1);
                        impostazioni::cambia(|imp| imp.inglese = inglese);
                        crate::testi::imposta_inglese(inglese);
                        aggiorna_suggerimento();
                        // la finestra si rifà con i testi nella nuova lingua
                        let v = VASSOIO.with(|x| x.get());
                        let _ = PostMessageW(Some(hwnd_da(v)), MSG_RIAPRI, WPARAM(0), LPARAM(0));
                    }
                    ID_ANIMAZIONE if cambiato => {
                        if let Some(i) = scelta(ctl) {
                            impostazioni::cambia(|imp| imp.animazione = i);
                        }
                    }
                    ID_VELOCITA if cambiato => {
                        if let Some(i) = scelta(ctl) {
                            impostazioni::cambia(|imp| imp.velocita = i);
                        }
                    }
                    ID_INTORNO if cambiato => {
                        if let Some(i) = scelta(ctl) {
                            impostazioni::cambia(|imp| imp.intorno = i);
                        }
                    }
                    ID_PER_CLIC if cambiato => {
                        if let Some(n) = scelta(ctl).and_then(|i| PER_CLIC.get(i)) {
                            impostazioni::cambia(|imp| imp.per_clic = *n);
                        }
                    }
                    ID_ACRILICO => {
                        let si = spuntata(ctl);
                        impostazioni::cambia(|imp| imp.acrilico = si);
                    }
                    ID_GALLEGGIA => {
                        let si = spuntata(ctl);
                        impostazioni::cambia(|imp| imp.galleggia = si);
                    }
                    ID_CHIUDI_DOPO => {
                        let si = spuntata(ctl);
                        impostazioni::cambia(|imp| imp.chiudi_dopo = si);
                    }
                    ID_AVVIO => crate::sfondo::imposta_avvio_automatico(spuntata(ctl)),
                    ID_VERSIONI => {
                        let si = spuntata(ctl);
                        impostazioni::cambia(|imp| imp.versioni = si);
                    }
                    ID_ESCLUDI if evento == EN_CHANGE => {
                        let mut buf = [0u16; 2048];
                        let n = GetWindowTextW(ctl, &mut buf) as usize;
                        let testo = String::from_utf16_lossy(&buf[..n]);
                        impostazioni::cambia(|imp| imp.escludi = testo);
                    }
                    ID_CHIUDI => {
                        let _ = DestroyWindow(hwnd);
                    }
                    ID_RIFAI => {
                        crate::sfondo::RIFAI_MAPPA.store(true, std::sync::atomic::Ordering::SeqCst);
                        fumetto(
                            t("Sto rifacendo la mappa", "Rebuilding the map"),
                            t("Avviso quando ho finito.", "I will tell you when it is done."),
                        );
                    }
                    ID_CRONOLOGIA => {
                        let domanda = t(
                            "Cancello la cronologia delle cartelle aperte? Le mappe dei dischi restano.",
                            "Clear the history of opened folders? The drive maps are kept.",
                        );
                        if MessageBoxW(Some(hwnd), &HSTRING::from(domanda), w!("Folder Explorer"), MB_YESNO | MB_ICONQUESTION) == IDYES {
                            crate::uso::CANCELLA.store(true, std::sync::atomic::Ordering::SeqCst);
                        }
                    }
                    ID_BENVENUTO => {
                        let _ = DestroyWindow(hwnd);
                        crate::benvenuto::apri();
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_NOTIFY => {
                if crate::albero::notifica(lparam) {
                    if let Ok(a) = GetDlgItem(Some(hwnd), ID_ALBERO) {
                        let scelta = crate::albero::scelta(a);
                        impostazioni::cambia(|imp| imp.dischi = scelta);
                        crate::sfondo::MAPPE_NUOVE.store(true, std::sync::atomic::Ordering::SeqCst);
                        crate::sfondo::SVEGLIA.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                LRESULT(0)
            }
            WM_HSCROLL => {
                let barra = HWND(lparam.0 as *mut _);
                let v = SendMessageW(barra, TBM_GETPOS, None, None).0.max(0) as u32;
                if GetDlgItem(Some(hwnd), ID_SCALA).is_ok_and(|b| b == barra) {
                    impostazioni::cambia(|imp| imp.scala = v.clamp(70, 200));
                    if let Ok(s) = GetDlgItem(Some(hwnd), ID_SCALA_TESTO) {
                        let _ = SetWindowTextW(s, &HSTRING::from(scritta_scala(v)));
                    }
                } else if GetDlgItem(Some(hwnd), ID_SCRITTE).is_ok_and(|b| b == barra) {
                    impostazioni::cambia(|imp| imp.scala_testo = v.clamp(70, 150));
                    if let Ok(s) = GetDlgItem(Some(hwnd), ID_SCRITTE_TESTO) {
                        let _ = SetWindowTextW(s, &HSTRING::from(scritta_scritte(v)));
                    }
                } else {
                    impostazioni::cambia(|imp| imp.trasparenza = v.min(100));
                    if let Ok(s) = GetDlgItem(Some(hwnd), ID_TRASP_TESTO) {
                        let _ = SetWindowTextW(s, &HSTRING::from(scritta_trasparenza(v)));
                    }
                }
                LRESULT(0)
            }
            m if colori(m, wparam).is_some() => colori(m, wparam).unwrap_or_default(),
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            MSG_REGISTRATO => {
                tasto_registrato(hwnd, wparam, ID_TASTO, ID_REGISTRA);
                LRESULT(0)
            }
            WM_DESTROY => {
                crate::tasti::smetti();
                OPZIONI.with(|o| o.set(0));
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// Icona del programma (risorsa numero 1 dell'exe), per le finestre.
pub(crate) fn icona_programma() -> HICON {
    unsafe {
        let ist = GetModuleHandleW(None).ok().map(|m| m.into());
        LoadIconW(ist, PCWSTR(1 as *const u16)).unwrap_or_default()
    }
}

/// Crea l'icona vicino all'orologio (da chiamare nel thread che smista i messaggi).
pub fn avvia() -> windows::core::Result<()> {
    unsafe {
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        });
        let ist = GetModuleHandleW(None)?;
        modo_scuro_programma();
        // icona piccola per vicino all'orologio, dalla risorsa dell'exe (build.rs); se manca, disegnata qui
        let piccola = LoadImageW(
            Some(ist.into()),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        )
        .map(|h| HICON(h.0))
        .unwrap_or_else(|_| crea_icona());
        ICONA.with(|i| i.set(piccola.0 as isize));
        let icona = icona_programma();

        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc_vassoio),
            hInstance: ist.into(),
            lpszClassName: w!("FolderExplorerVassoio"),
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc_opzioni),
            hInstance: ist.into(),
            lpszClassName: w!("FolderExplorerOpzioni"),
            hIcon: icona,
            hbrBackground: pennello_fondo(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        let v = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("FolderExplorerVassoio"),
            w!("Folder Explorer"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(ist.into()),
            None,
        )?;
        VASSOIO.with(|x| x.set(v.0 as isize));
        VASSOIO_GLOBALE.store(v.0 as isize, Ordering::SeqCst);
        TASKBAR_CREATA.with(|t| t.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        aggiungi_icona(v);
        // la lettura dei dischi può essere partita prima dell'icona
        if crate::sfondo::IN_CORSO.load(Ordering::SeqCst) {
            SetTimer(Some(v), TIMER_AVANZA, 120, None);
        }
    }
    Ok(())
}

/// Toglie l'icona (all'uscita).
pub fn chiudi() {
    let v = VASSOIO.with(|x| x.get());
    if v != 0 {
        togli_icona(hwnd_da(v));
    }
}
