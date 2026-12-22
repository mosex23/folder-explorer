// Finestra di Benvenuto: al primo avvio su un PC (o da Opzioni → Configurazione iniziale…).
// Si scelgono lingua, tasto, tema, avvio con Windows e i dischi da mappare;
// "Inizia" salva tutto e fa partire la lettura dei dischi in sottofondo.

use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, GetSystemMetrics, IDC_ARROW, LoadCursorW, PostMessageW,
    RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_NOTIFY, WNDCLASSW, WS_CAPTION, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
};
use windows::core::{HSTRING, w};

use crate::impostazioni;
use crate::temi::TEMI;
use crate::testi::t;
use crate::vassoio::{BM_GETCHECK, BS_PUSHBUTTON, CB_GETCURSEL, CBN_SELCHANGE, Finestra};

const ID_LINGUA: i32 = 301;
const ID_TASTO: i32 = 302;
const ID_TEMA: i32 = 303;
const ID_AVVIO: i32 = 304;
const ID_INIZIA: i32 = 305;
const ID_ALBERO: i32 = 306;
const ID_REGISTRA: i32 = 307;
/// rifà la finestra nella nuova lingua
const MSG_RIFAI: u32 = WM_APP + 20;

thread_local! {
    static FINESTRA: Cell<isize> = const { Cell::new(0) };
    /// dischi e cartelle scelti (resta uguale quando si cambia lingua)
    static SCELTA: RefCell<String> = const { RefCell::new(String::new()) };
    static AVVIO: Cell<bool> = const { Cell::new(true) };
    static CLASSE: Cell<bool> = const { Cell::new(false) };
}

fn hwnd_da(v: isize) -> HWND {
    HWND(v as *mut _)
}

/// Apre la finestra (se è già aperta la porta davanti).
pub fn apri() {
    let gia = FINESTRA.with(|f| f.get());
    if gia != 0 {
        unsafe {
            let _ = ShowWindow(hwnd_da(gia), SW_SHOW);
            let _ = SetForegroundWindow(hwnd_da(gia));
        }
        return;
    }
    let imp = impostazioni::leggi();
    // al primo avvio: tutti i dischi
    SCELTA.with(|s| *s.borrow_mut() = imp.dischi.clone());
    AVVIO.with(|a| a.set(!imp.configurato || crate::sfondo::avvio_automatico()));
    crea();
}

fn crea() {
    unsafe {
        let Ok(ist) = GetModuleHandleW(None) else { return };
        if !CLASSE.with(|c| c.replace(true)) {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc_benvenuto),
                hInstance: ist.into(),
                lpszClassName: w!("FolderExplorerBenvenuto"),
                hIcon: crate::vassoio::icona_programma(),
                hbrBackground: crate::vassoio::pennello_fondo(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            });
        }
        let imp = impostazioni::leggi();
        let en = crate::testi::inglese();
        let scelta = SCELTA.with(|s| s.borrow().clone());

        let k = GetDpiForSystem() as f32 / 96.0;
        crate::vassoio::prepara_font(k);
        let y_dischi = 312;
        let alto_dischi = 220;
        let y_fondo = y_dischi + alto_dischi + 20;
        let (l, h) = ((660.0 * k) as i32, ((y_fondo + 136) as f32 * k) as i32);
        let x = (GetSystemMetrics(SM_CXSCREEN) - l) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let Ok(f) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("FolderExplorerBenvenuto"),
            &HSTRING::from(t("Folder Explorer — Benvenuto", "Folder Explorer — Welcome")),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            l,
            h,
            None,
            None,
            Some(ist.into()),
            None,
        ) else {
            return;
        };
        FINESTRA.with(|x| x.set(f.0 as isize));
        crate::vassoio::titolo_scuro(f);
        let w = Finestra { f, k };
        let (x1, x2, lc) = (24, 334, 286);

        w.titolo(t("Benvenuto in Folder Explorer", "Welcome to Folder Explorer"), (x1, 16, 600, 24));
        w.scritta(
            t(
                "Tieni premuto un tasto e scrivi l'inizio del nome di una cartella: intorno alle lettere \
                 compaiono le cartelle più usate che cominciano così. Tutto si può cambiare dopo nelle \
                 Opzioni (tasto destro sull'icona vicino all'orologio).",
                "Hold a key and type the beginning of a folder name: your most used folders starting \
                 that way appear around the letters. Everything can be changed later in Options \
                 (right-click the icon next to the clock).",
            ),
            (x1, 46, 600, 60),
        );

        w.scritta(t("Lingua", "Language"), (x1, 116, lc, 20));
        w.elenco(&["Italiano".to_string(), "English".to_string()], en as usize, (x1, 138, lc), ID_LINGUA);
        w.scritta(t("Tasto da tenere premuto (+ una lettera)", "Key to hold down (+ a letter)"), (x2, 116, lc, 20));
        crate::vassoio::campo_tasto(&w, (x2, 138, lc), ID_TASTO, ID_REGISTRA);

        w.scritta(t("Tema", "Theme"), (x1, 180, lc, 20));
        let temi: Vec<String> = TEMI.iter().map(|t| t.nome().to_string()).collect();
        w.elenco(&temi, imp.tema, (x1, 202, lc), ID_TEMA);
        w.casella(t("Avvia con Windows", "Start with Windows"), AVVIO.with(|a| a.get()), (x2, 204, lc, 24), ID_AVVIO);

        w.titolo(t("Dischi e cartelle da mappare", "Drives and folders to map"), (x1, 244, 600, 22));
        w.scritta(
            t(
                "Un disco intero o solo alcune cartelle ([+] per aprire), ognuna con le sottocartelle. \
                 La prima lettura dura qualche minuto, poi si aggiorna da sola ogni giorno.",
                "A whole drive or just some folders ([+] to open), each with its subfolders. \
                 The first reading takes a few minutes, then it updates itself every day.",
            ),
            (x1, 266, 600, 40),
        );
        crate::albero::crea(&w, (x1, y_dischi, 600, alto_dischi), ID_ALBERO, &scelta);

        w.scritta(
            t(
                "Per mettere prima le cartelle più usate, Folder Explorer ricorda quali cartelle apri in Esplora \
                 risorse, solo dentro i dischi e le cartelle scelti. Resta tutto su questo PC; la cronologia si \
                 cancella dalle Opzioni. Con la X si esce senza salvare.",
                "To show your most used folders first, Folder Explorer remembers which folders you open in File \
                 Explorer, only inside the chosen drives and folders. Everything stays on this PC; the history can \
                 be cleared in Options. The X quits without saving.",
            ),
            (x1, y_fondo - 4, 466, 88),
        );
        w.controllo(w!("BUTTON"), t("Inizia", "Start"), BS_PUSHBUTTON | WS_TABSTOP.0, (504, y_fondo, 120, 34), ID_INIZIA);

        let _ = SetWindowPos(f, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(f);
    }
}

fn spuntata(hwnd: HWND, id: i32) -> bool {
    unsafe { GetDlgItem(Some(hwnd), id).is_ok_and(|c| SendMessageW(c, BM_GETCHECK, None, None).0 == 1) }
}

/// Legge l'albero e la casella dell'avvio prima di chiudere o rifare la finestra.
fn ricorda(hwnd: HWND) {
    if let Ok(a) = unsafe { GetDlgItem(Some(hwnd), ID_ALBERO) } {
        let s = crate::albero::scelta(a);
        SCELTA.with(|x| *x.borrow_mut() = s);
    }
    AVVIO.with(|a| a.set(spuntata(hwnd, ID_AVVIO)));
}

/// "Inizia": salva e fa partire la mappatura (la X invece annulla).
fn inizia(hwnd: HWND) {
    ricorda(hwnd);
    let scelta = SCELTA.with(|s| s.borrow().clone());
    impostazioni::cambia(|imp| {
        imp.dischi = scelta;
        imp.configurato = true;
    });
    crate::sfondo::imposta_avvio_automatico(AVVIO.with(|a| a.get()));
    crate::sfondo::MAPPE_NUOVE.store(true, Ordering::SeqCst);
    crate::sfondo::RIFAI_MAPPA.store(true, Ordering::SeqCst);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    crate::vassoio::fumetto(
        t("Sto leggendo i dischi", "Reading the drives"),
        t(
            "Ci vuole qualche minuto: avviso quando la mappa è pronta.",
            "It takes a few minutes: I will tell you when the map is ready.",
        ),
    );
}

unsafe extern "system" fn proc_benvenuto(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND => {
                let (id, evento) = ((wparam.0 & 0xffff) as i32, ((wparam.0 >> 16) & 0xffff) as u32);
                let ctl = HWND(lparam.0 as *mut _);
                let scelta = || usize::try_from(SendMessageW(ctl, CB_GETCURSEL, None, None).0).ok();
                let cambiato = evento == CBN_SELCHANGE;
                match id {
                    ID_LINGUA if cambiato => {
                        let inglese = scelta() == Some(1);
                        impostazioni::cambia(|imp| imp.inglese = inglese);
                        crate::testi::imposta_inglese(inglese);
                        crate::vassoio::aggiorna_suggerimento();
                        let _ = PostMessageW(Some(hwnd), MSG_RIFAI, WPARAM(0), LPARAM(0));
                    }
                    _ if crate::vassoio::etichetta_cliccata(hwnd, id, evento) => {}
                    _ if crate::vassoio::comando_tasto(hwnd, id, evento, ID_TASTO, ID_REGISTRA) => {}
                    ID_TEMA if cambiato => {
                        if let Some(i) = scelta() {
                            impostazioni::cambia(|imp| imp.tema = i);
                        }
                    }
                    ID_INIZIA => inizia(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_NOTIFY => {
                crate::albero::notifica(lparam);
                LRESULT(0)
            }
            m if m == MSG_RIFAI => {
                ricorda(hwnd);
                FINESTRA.with(|f| f.set(0));
                let _ = DestroyWindow(hwnd);
                crea();
                LRESULT(0)
            }
            m if crate::vassoio::colori(m, wparam).is_some() => crate::vassoio::colori(m, wparam).unwrap_or_default(),
            WM_CLOSE => {
                // la X annulla: non salva niente. Al primo avvio chiude il programma
                // (senza scelta dei dischi non serve e non deve ricordare niente).
                let primo_avvio = !impostazioni::leggi().configurato;
                let _ = DestroyWindow(hwnd);
                if primo_avvio {
                    crate::vassoio::chiudi_programma();
                }
                LRESULT(0)
            }
            crate::vassoio::MSG_REGISTRATO => {
                crate::vassoio::tasto_registrato(hwnd, wparam, ID_TASTO, ID_REGISTRA);
                LRESULT(0)
            }
            WM_DESTROY => {
                crate::tasti::smetti();
                if FINESTRA.with(|f| f.get()) == hwnd.0 as isize {
                    FINESTRA.with(|f| f.set(0));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
