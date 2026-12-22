// Diagramma a nodi in stile mappa (colori e stile dal tema scelto nelle Opzioni).
// Compare con Bloc Maiusc + lettera, si chiude lasciando Bloc Maiusc.
//   cerchio grande blu   = cartella più usata con quell'iniziale (al centro, ferma)
//   cerchi grandi colorati = le altre 5 con la stessa iniziale (ognuna col suo colore)
//   pallini grigi        = cartelle che la contengono, fino al disco
//   pallini colorati     = sottocartelle (escono con un clic, col colore del ramo)
// Clic = espande/richiude le sottocartelle (il nodo resta dov'è e diventa un cerchio grande).
// Trascina = sposta il nodo (resta dove lo lasci). Doppio clic = apre in Esplora risorse.
// I nodi si respingono, le linee fanno da molle e tutto galleggia piano.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Factory,
    ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_LIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_EMERGENCY_BREAK, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    PAINTSTRUCT,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, HWND_TOPMOST, IDC_ARROW,
    KillTimer, LoadCursorW, MA_NOACTIVATE, MSG, PostMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
    SW_SHOWNORMAL, SWP_NOACTIVATE, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    WM_APP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, s, w};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::System::LibraryLoader::GetProcAddress;
use windows_numerics::Vector2;

use crate::cerca::{self, Indice};
use crate::impostazioni::{self, Impostazioni};
use crate::temi::{Rgb, Stile, TEMI, Tema};
use crate::testi::t;
use crate::tasti;
use crate::uso::{self, Registro};

const MSG_LETTERA: u32 = WM_APP + 1;
const MSG_RILASCIO: u32 = WM_APP + 2;
/// sottocartelle lette in sottofondo (wparam = numero della richiesta)
const MSG_FIGLI: u32 = WM_APP + 3;
/// Backspace con il tasto tenuto: toglie l'ultima lettera scritta
const MSG_INDIETRO: u32 = WM_APP + 4;

// ---------- lettura delle sottocartelle in sottofondo ----------
// Un NAS lento non deve bloccare la mappa: le cartelle si leggono in 4 thread
// e la risposta arriva con MSG_FIGLI; quelle arrivate tardi (nodo chiuso, altra lettera) si buttano.

/// richieste da leggere: (numero, finestra, cartella)
type Lavoro = (u64, isize, String);
static CODA_FIGLI: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<Lavoro>>> = std::sync::OnceLock::new();
/// risposte pronte: numero della richiesta -> sottocartelle (None = cartella non leggibile)
static RISPOSTE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u64, Option<Vec<String>>>>> =
    std::sync::LazyLock::new(Default::default);

fn chiedi_figli(numero: u64, hwnd: HWND, cartella: String) {
    let coda = CODA_FIGLI.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Lavoro>();
        let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
        for _ in 0..4 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                loop {
                    let Ok((numero, finestra, cartella)) = rx.lock().unwrap().recv() else { return };
                    let figli = leggi_figli(&cartella);
                    RISPOSTE.lock().unwrap().insert(numero, figli);
                    unsafe {
                        let _ = PostMessageW(Some(HWND(finestra as *mut _)), MSG_FIGLI, WPARAM(numero as usize), LPARAM(0));
                    }
                }
            });
        }
        std::sync::Mutex::new(tx)
    });
    let _ = coda.lock().unwrap().send((numero, hwnd.0 as isize, cartella));
}

/// Una lettura di sottocartelle in corso, con quello che serve per mostrarle quando arriva.
struct Attesa {
    padre: u32,
    percorso: String,
    salta: usize,
    da: Option<(f32, f32)>,
    /// per cambio di lettera o chiusura della mappa: le risposte di prima si buttano
    giro: u64,
}
const TIMER: usize = 1;

/// Tipi di animazione con cui compaiono le cartelle (italiano, inglese)
pub const ANIMAZIONI: [(&str, &str); 5] = [
    ("Rimbalzo", "Bounce"),
    ("Morbida", "Smooth"),
    ("Elastica", "Elastic"),
    ("Dissolvenza", "Fade"),
    ("Nessuna", "None"),
];
const RIMBALZO: usize = 0;
const MORBIDA: usize = 1;
const ELASTICA: usize = 2;
const DISSOLVENZA: usize = 3;
const NESSUNA: usize = 4;

/// Velocità delle animazioni (italiano, inglese, moltiplicatore)
pub const VELOCITA: [(&str, &str, f32); 3] = [("Lenta", "Slow", 0.55), ("Normale", "Normal", 1.0), ("Veloce", "Fast", 1.8)];

#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    Centro,
    Alternativa,
    Genitore,
    Figlio,
    Altri,
}

struct Nodo {
    id: u32,
    percorso: String,
    etichetta: String,
    tipo: Tipo,
    colore: Rgb,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// raggio disegnato (cresce piano quando il nodo diventa un cerchio grande)
    rv: f32,
    fisso: bool,
    espanso: bool,
    /// nodo che l'ha fatto uscire con un clic (None = nodo di partenza)
    origine: Option<u32>,
    /// 0 -> 1 mentre compare
    nascita: f32,
    /// Some(0 -> 1) mentre sparisce
    morte: Option<f32>,
    /// luminosità attuale (scende quando il mouse è su un altro nodo)
    luce: f32,
    /// true = il mouse è su un nodo non collegato a questo: si attenua
    basso: bool,
    fase: f32,
    /// per il nodo "+N": quante sottocartelle del padre sono già mostrate
    gia_mostrati: usize,
}

struct Legame {
    a: u32,
    b: u32,
    origine: Option<u32>,
    lunghezza: f32,
    debole: bool,
}

struct Trascina {
    id: u32,
    x0: f32,
    y0: f32,
    mosso: bool,
}

struct Grafica {
    rt: ID2D1HwndRenderTarget,
    tinta: ID2D1SolidColorBrush,
    testo_dx: IDWriteTextFormat,
    testo_sx: IDWriteTextFormat,
    testo_grande: IDWriteTextFormat,
    testo_centro: IDWriteTextFormat,
    testo_info: IDWriteTextFormat,
    /// lettere scritte, al centro (grandi e, se sono tante, più piccole)
    testo_lettera: IDWriteTextFormat,
    testo_lettera_piccola: IDWriteTextFormat,
}

struct Stato {
    hwnd: HWND,
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    g: Option<Grafica>,
    indice: Indice,
    registro: Registro,
    /// lettere scritte tenendo il tasto (es. "PRO")
    prefisso: String,
    /// cartella di cui si vedono le cartelle superiori (quella su cui è passato il mouse)
    catena_di: Option<u32>,
    /// cartelle fissate col tasto destro
    fissate: Vec<String>,
    nodi: Vec<Nodo>,
    legami: Vec<Legame>,
    prossimo_id: u32,
    sopra: Option<u32>,
    trascina: Option<Trascina>,
    inizio: Instant,
    ultimo: Instant,
    comparsa: f32,
    imp: Impostazioni,
    /// messaggio breve in basso (es. "nessuna sottocartella") e quando è comparso
    avviso: Option<(String, Instant)>,
    /// nodo aperto o chiuso dall'ultimo clic (un doppio clic lo rimette com'era)
    ultimo_clic: Option<u32>,
    /// letture di sottocartelle in corso (numero della richiesta -> chi le aspetta)
    attese: std::collections::HashMap<u64, Attesa>,
    /// ultima richiesta di ogni nodo: le risposte più vecchie si buttano
    ultima_richiesta: std::collections::HashMap<u32, u64>,
    prossima_richiesta: u64,
    /// cresce a ogni lettera e a ogni chiusura della mappa
    giro: u64,
    l: f32,
    h: f32,
    /// grandezza dei nodi (dpi dello schermo × scelta nelle Opzioni)
    s: f32,
    /// grandezza delle scritte
    st: f32,
}

thread_local! {
    static STATO: RefCell<Option<Stato>> = const { RefCell::new(None) };
}

fn colore(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rgba(c: Rgb, a: f32) -> D2D1_COLOR_F {
    colore(c.0, c.1, c.2, a)
}

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

fn cerchio(x: f32, y: f32, r: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: v2(x, y), radiusX: r, radiusY: r }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// oscilla un paio di volte prima di fermarsi
fn ease_out_elastic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * (2.0 * std::f32::consts::PI / 3.0)).sin() + 1.0
}

/// rimbalzo finale (il nodo "esce" un po' più grande e poi si assesta)
fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (c1, c3) = (1.70158, 2.70158);
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Etichetta del nodo: nome della cartella, o "C:\" per la radice.
fn etichetta(p: &str) -> String {
    let n = cerca::nome(p);
    if n.is_empty() || n.ends_with(':') { p.to_string() } else { n.to_string() }
}

/// Sottocartelle (solo cartelle vere, niente link), più usate prima, poi in ordine di nome.
/// (None se la cartella non si legge, es. NAS spento). L'ordine per uso si fa dopo, con `ordina_figli`.
fn leggi_figli(p: &str) -> Option<Vec<String>> {
    let voci = std::fs::read_dir(p).ok()?;
    Some(
        voci.flatten()
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .map(|e| e.path().to_string_lossy().into_owned())
            .collect(),
    )
}

fn ordina_figli(v: &mut [String], registro: &Registro) {
    let uso = |x: &String| registro.get(&x.to_lowercase()).map(|v| v.conteggio).unwrap_or(0);
    v.sort_by(|a, b| uso(b).cmp(&uso(a)).then_with(|| a.to_lowercase().cmp(&b.to_lowercase())));
}

/// Genitori dal genitore diretto fino alla radice.
fn genitori(p: &str) -> Vec<String> {
    Path::new(p).ancestors().skip(1).map(|a| a.to_string_lossy().into_owned()).filter(|s| !s.is_empty()).collect()
}

impl Stato {
    // ---------- grafica ----------

    fn crea_grafica(&mut self) -> windows::core::Result<()> {
        unsafe {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let hprops = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: D2D_SIZE_U { width: self.l as u32, height: self.h as u32 },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = self.d2d.CreateHwndRenderTarget(&props, &hprops)?;
            let tinta = rt.CreateSolidColorBrush(&colore(1.0, 1.0, 1.0, 1.0), None)?;
            let formato = |dim: f32,
                           peso: DWRITE_FONT_WEIGHT,
                           allinea: DWRITE_TEXT_ALIGNMENT|
             -> windows::core::Result<IDWriteTextFormat> {
                let f = self.dw.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    peso,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    dim * self.st,
                    w!("it-it"),
                )?;
                f.SetTextAlignment(allinea)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let segno = self.dw.CreateEllipsisTrimmingSign(&f)?;
                let t = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                f.SetTrimming(&t, &segno)?;
                Ok(f)
            };
            let testo_dx = formato(14.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let testo_sx = formato(14.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)?;
            let testo_grande = formato(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            // dentro i cerchi il nome va a capo (anche spezzando una parola lunga): più grande il nodo, più testo ci sta
            testo_grande.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
            let testo_centro = formato(18.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            let testo_info = formato(14.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let testo_lettera = formato(44.0, DWRITE_FONT_WEIGHT_LIGHT, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            let testo_lettera_piccola = formato(26.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            self.g = Some(Grafica {
                rt,
                tinta,
                testo_dx,
                testo_sx,
                testo_grande,
                testo_centro,
                testo_info,
                testo_lettera,
                testo_lettera_piccola,
            });
        }
        Ok(())
    }

    /// Porta la finestra sullo schermo dove sta il mouse.
    fn mostra(&mut self) {
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let RECT { left, top, right, bottom } = mi.rcMonitor;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), left, top, right - left, bottom - top, SWP_NOACTIVATE);
            self.l = (right - left) as f32;
            self.h = (bottom - top) as f32;
            self.imp = impostazioni::leggi();
            let dpi = GetDpiForWindow(self.hwnd) as f32 / 96.0;
            self.s = dpi * self.imp.scala as f32 / 100.0;
            self.st = dpi * self.imp.scala_testo as f32 / 100.0;
            if let Err(e) = self.crea_grafica() {
                eprintln!("Errore grafica: {e}");
            }
            self.imp = impostazioni::leggi();
            let sf = self.tema().sfondo;
            let tinta = ((sf.2 * 255.0) as u32) << 16 | ((sf.1 * 255.0) as u32) << 8 | (sf.0 * 255.0) as u32;
            let alfa = ((1.0 - self.imp.trasparenza as f32 / 100.0) * 0.5 * 255.0) as u32;
            acrilico(self.hwnd, self.imp.acrilico, alfa << 24 | tinta);
            self.comparsa = 0.0;
            self.ultimo = Instant::now();
            SetTimer(Some(self.hwnd), TIMER, 15, None);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    fn nascondi(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if self.trascina.take().is_some() {
                let _ = ReleaseCapture();
            }
        }
        self.g = None;
        self.sopra = None;
        self.giro += 1; // le letture ancora in corso non servono più
        self.attese.clear();
    }

    fn visibile(&self) -> bool {
        self.g.is_some()
    }

    fn tema(&self) -> &'static Tema {
        &TEMI[self.imp.tema.min(TEMI.len() - 1)]
    }

    // ---------- grafo ----------

    fn nodo(&self, id: u32) -> Option<&Nodo> {
        self.nodi.iter().find(|n| n.id == id)
    }

    fn nodo_mut(&mut self, id: u32) -> Option<&mut Nodo> {
        self.nodi.iter_mut().find(|n| n.id == id)
    }

    fn cerca_percorso(&self, p: &str) -> Option<u32> {
        let p = p.to_lowercase();
        self.nodi.iter().find(|n| n.morte.is_none() && n.percorso.to_lowercase() == p).map(|n| n.id)
    }

    /// Raggio verso cui tende il nodo.
    fn raggio(&self, n: &Nodo) -> f32 {
        let s = self.s;
        match n.tipo {
            Tipo::Centro => 62.0 * s,
            _ if n.espanso || n.tipo == Tipo::Alternativa => 44.0 * s,
            Tipo::Altri => 5.0 * s,
            _ => {
                let c = self.registro.get(&n.percorso.to_lowercase()).map(|v| v.conteggio).unwrap_or(0) as f32;
                (6.5 + 1.3 * (1.0 + c).ln()).min(10.0) * s
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn aggiungi(&mut self, percorso: String, etichetta: String, tipo: Tipo, colore: Rgb, x: f32, y: f32, origine: Option<u32>) -> u32 {
        let id = self.prossimo_id;
        self.prossimo_id += 1;
        self.nodi.push(Nodo {
            id,
            percorso,
            etichetta,
            tipo,
            colore,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            rv: 0.0,
            fisso: false,
            espanso: false,
            origine,
            nascita: 0.0,
            morte: None,
            luce: 1.0,
            basso: false,
            fase: (id as f32 * 2.399) % std::f32::consts::TAU,
            gia_mostrati: 0,
        });
        let r = self.raggio(self.nodi.last().unwrap());
        self.nodi.last_mut().unwrap().rv = r;
        id
    }

    fn lega(&mut self, a: u32, b: u32, origine: Option<u32>, lunghezza: f32, debole: bool) {
        self.legami.push(Legame { a, b, origine, lunghezza: lunghezza * self.s, debole });
    }

    /// Al centro le lettere scritte, intorno le cartelle che cominciano così:
    /// prima quelle fissate, poi le più usate.
    fn cerca_prefisso(&mut self) {
        self.giro += 1; // le sottocartelle ancora in lettura per le lettere di prima si buttano
        self.attese.clear();
        self.ultima_richiesta.clear();
        self.nodi.clear();
        self.legami.clear();
        self.sopra = None;
        self.catena_di = None;
        self.ultimo_clic = None;
        if self.prefisso.is_empty() {
            return;
        }
        let esclusi = self.imp.esclusi();
        let pre = self.prefisso.to_lowercase();
        let fuori = |p: &str| esclusi.iter().any(|e| p.to_lowercase().contains(e.as_str()));
        let mut trovate: Vec<String> = self
            .fissate
            .iter()
            .filter(|p| cerca::comincia_con(p, &pre) && !fuori(p) && cerca::ancora_li(p))
            .take(12)
            .cloned()
            .collect();
        let posti = self.imp.intorno.max(1).max(trovate.len());
        for (p, _) in self.indice.cerca(&self.registro, &self.prefisso, posti, &esclusi) {
            if trovate.len() >= posti {
                break;
            }
            if !trovate.iter().any(|f| f.to_lowercase() == p.to_lowercase()) {
                trovate.push(p.to_string());
            }
        }
        if trovate.is_empty() {
            return;
        }
        let (cx, cy, s) = (self.l / 2.0, self.h / 2.0, self.s);
        let c = self.aggiungi(String::new(), self.prefisso.clone(), Tipo::Centro, self.tema().centro, cx, cy, None);
        if let Some(n) = self.nodo_mut(c) {
            n.fisso = true;
        }
        // le cartelle tutto intorno, a partire dall'alto in senso orario
        let k = trovate.len() as f32;
        for (i, p) in trovate.iter().enumerate() {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * i as f32 / k;
            let (x, y) = (cx + a.cos() * 270.0 * s, cy + a.sin() * 230.0 * s);
            let id = self.aggiungi(p.clone(), etichetta(p), Tipo::Alternativa, self.tema().rami[i % 6], x, y, None);
            if let Some(n) = self.nodo_mut(id) {
                n.nascita = -(i as f32 + 1.0) * 0.05;
            }
            self.lega(c, id, None, 150.0, true);
        }
    }

    /// Passando col mouse su una cartella intorno al centro escono le sue cartelle superiori
    /// fino al disco (quelle della cartella di prima spariscono).
    fn mostra_catena(&mut self, id: u32) {
        if self.catena_di == Some(id) {
            return;
        }
        let vecchi: Vec<u32> = self.nodi.iter().filter(|n| n.tipo == Tipo::Genitore && n.morte.is_none()).map(|n| n.id).collect();
        for &v in &vecchi {
            self.richiudi(v); // anche le sottocartelle aperte da una cartella della catena
            if let Some(n) = self.nodo_mut(v) {
                n.morte = Some(0.0);
            }
        }
        self.legami.retain(|l| !vecchi.contains(&l.a) && !vecchi.contains(&l.b));
        let Some(n) = self.nodo(id) else { return };
        let (fx, fy, percorso) = (n.x, n.y, n.percorso.clone());
        // la cartella resta ferma dov'è, così il mouse non la perde
        if let Some(n) = self.nodo_mut(id) {
            n.fisso = true;
            n.vx = 0.0;
            n.vy = 0.0;
        }
        self.catena_di = Some(id);
        let (cx, cy, s) = (self.l / 2.0, self.h / 2.0, self.s);
        let a = (fy - cy).atan2(fx - cx); // verso fuori, lontano dal centro
        let mut prec = id;
        for (k, p) in genitori(&percorso).into_iter().enumerate() {
            if let Some(gia) = self.cerca_percorso(&p) {
                self.lega(prec, gia, None, 80.0, false); // c'è già sulla mappa: solo la linea
                break;
            }
            let kf = k as f32 + 1.0;
            let ak = a + 0.12 * kf;
            let (x, y) = (fx + ak.cos() * (30.0 + 55.0 * kf) * s, fy + ak.sin() * (30.0 + 55.0 * kf) * s);
            let g = self.aggiungi(p.clone(), etichetta(&p), Tipo::Genitore, self.tema().genitori, x, y, None);
            if let Some(n) = self.nodo_mut(g) {
                n.nascita = -kf * 0.04;
            }
            self.lega(prec, g, None, 55.0, false);
            prec = g;
        }
    }

    /// Tasto destro: fissa la cartella (compare sempre per prima con il suo inizio) o la toglie.
    fn fissa(&mut self, id: u32) {
        let Some(n) = self.nodo(id).filter(|n| !matches!(n.tipo, Tipo::Centro | Tipo::Altri)) else { return };
        let p = n.percorso.clone();
        let ora = crate::fissate::cambia(&p);
        self.fissate = crate::fissate::carica();
        let iniziale: String = cerca::nome(&p).chars().take(1).flat_map(char::to_uppercase).collect();
        let testo = if ora {
            format!("{}: {} {iniziale}", etichetta(&p), t("fissata, compare sempre per prima con", "pinned, always shown first with"))
        } else {
            format!("{}: {}", etichetta(&p), t("non più fissata", "unpinned"))
        };
        self.avviso = Some((testo, Instant::now()));
    }

    fn fissata(&self, p: &str) -> bool {
        let p = p.to_lowercase();
        self.fissate.iter().any(|f| f.to_lowercase() == p)
    }

    /// Clic: fa uscire le sottocartelle dal nodo, o le richiude.
    fn espandi(&mut self, id: u32) {
        let Some(n) = self.nodo(id).filter(|n| n.tipo != Tipo::Centro) else { return };
        if n.tipo == Tipo::Altri {
            let (origine, gia) = (n.origine, n.gia_mostrati);
            let (x, y) = (n.x, n.y);
            self.rimuovi(id);
            if let Some(o) = origine {
                let padre = self.nodo(o).map(|p| p.percorso.clone()).unwrap_or_default();
                self.fai_uscire(o, &padre, gia, Some((x, y)));
            }
            return;
        }
        if n.espanso {
            self.richiudi(id);
        } else {
            let p = n.percorso.clone();
            if let Some(n) = self.nodo_mut(id) {
                n.espanso = true;
                n.fisso = true; // resta dov'è
                n.vx = 0.0;
                n.vy = 0.0;
            }
            self.fai_uscire(id, &p, 0, None);
        }
    }

    /// Chiede le sottocartelle in sottofondo; quando arrivano escono dal nodo (`figli_arrivati`).
    fn fai_uscire(&mut self, padre: u32, percorso: &str, salta: usize, da: Option<(f32, f32)>) {
        self.prossima_richiesta += 1;
        let numero = self.prossima_richiesta;
        self.ultima_richiesta.insert(padre, numero);
        self.attese.insert(numero, Attesa { padre, percorso: percorso.to_string(), salta, da, giro: self.giro });
        chiedi_figli(numero, self.hwnd, percorso.to_string());
    }

    /// Risposta di una lettura in sottofondo: la mostra solo se serve ancora.
    fn figli_arrivati(&mut self, numero: u64) {
        let figli = RISPOSTE.lock().unwrap().remove(&numero);
        let Some(a) = self.attese.remove(&numero) else { return };
        let Some(figli) = figli else { return };
        let ancora = a.giro == self.giro
            && self.ultima_richiesta.get(&a.padre) == Some(&numero)
            && self.nodo(a.padre).is_some_and(|n| n.morte.is_none() && (n.espanso || a.da.is_some()));
        if !ancora {
            return;
        }
        let Some(mut figli) = figli else {
            let motivo = if cerca::ancora_li(&a.percorso) {
                t("non raggiungibile adesso", "not reachable right now")
            } else {
                t("non c'è più (spostata o cancellata)", "no longer exists (moved or deleted)")
            };
            self.avviso = Some((format!("{}: {motivo}", etichetta(&a.percorso)), Instant::now()));
            if let Some(n) = self.nodo_mut(a.padre) {
                n.espanso = false; // così un altro clic riprova
            }
            // il ramo è già tornato chiuso: un doppio clic non deve riaprirlo
            if self.ultimo_clic == Some(a.padre) {
                self.ultimo_clic = None;
            }
            return;
        };
        ordina_figli(&mut figli, &self.registro);
        self.mostra_figli(a.padre, &a.percorso, figli, a.salta, a.da);
    }

    fn mostra_figli(&mut self, padre: u32, percorso: &str, figli: Vec<String>, salta: usize, da: Option<(f32, f32)>) {
        let Some(pn) = self.nodo(padre) else { return };
        let (px, py) = da.unwrap_or((pn.x, pn.y));
        let col = pn.colore;
        let esclusi = self.imp.esclusi();
        let figli: Vec<String> = figli
            .into_iter()
            .filter(|f| !esclusi.iter().any(|e| f.to_lowercase().contains(e.as_str())))
            .collect();
        let totale = figli.len();
        if totale == 0 {
            self.avviso = Some((format!("{}: {}", etichetta(percorso), t("nessuna sottocartella", "no subfolders")), Instant::now()));
        }
        let mostrati: Vec<String> = figli.into_iter().skip(salta).take(self.imp.per_clic).collect();
        let n = mostrati.len() as f32 + 1.0;
        // direzione "verso fuori": lontano dal centro dello schermo
        let al_centro = (px - self.l / 2.0).abs() < 1.0 && (py - self.h / 2.0).abs() < 1.0;
        let base = (py - self.h / 2.0).atan2(px - self.l / 2.0);
        let ventaglio = if al_centro { std::f32::consts::TAU } else { 2.4 };
        let k = mostrati.len();
        let (anim, s) = (self.imp.animazione, self.s);
        for (i, p) in mostrati.into_iter().enumerate() {
            let a = base - ventaglio / 2.0 + ventaglio * (i as f32 + 0.5) / n;
            if let Some(gia) = self.cerca_percorso(&p) {
                self.lega(padre, gia, Some(padre), 70.0, false); // c'era già: solo la linea
                continue;
            }
            let id = self.aggiungi(p.clone(), etichetta(&p), Tipo::Figlio, col, px + a.cos() * 4.0, py + a.sin() * 4.0, Some(padre));
            if let Some(nn) = self.nodo_mut(id) {
                spinta(nn, a, i, anim, s);
            }
            self.lega(padre, id, Some(padre), 60.0 + (i % 3) as f32 * 22.0, false);
        }
        let resto = totale.saturating_sub(salta + k);
        if resto > 0 {
            let a = base + ventaglio / 2.0 - ventaglio * 0.5 / n;
            let id = self.aggiungi(String::new(), format!("+{resto} {}", t("altre", "more")), Tipo::Altri, self.tema().genitori, px + a.cos() * 4.0, py + a.sin() * 4.0, Some(padre));
            if let Some(nn) = self.nodo_mut(id) {
                nn.gia_mostrati = salta + k;
                spinta(nn, a, k, anim, s);
            }
            self.lega(padre, id, Some(padre), 90.0, true);
        }
    }

    /// Fa sparire tutto ciò che è uscito da questo nodo (anche a più livelli).
    fn richiudi(&mut self, id: u32) {
        let mut via: HashSet<u32> = HashSet::new();
        let mut coda = vec![id];
        while let Some(x) = coda.pop() {
            for n in &self.nodi {
                if n.origine == Some(x) && via.insert(n.id) {
                    coda.push(n.id);
                }
            }
        }
        for n in self.nodi.iter_mut() {
            if via.contains(&n.id) && n.morte.is_none() {
                n.morte = Some(0.0);
            }
            if n.id == id {
                n.espanso = false;
            }
        }
        // le linee aggiunte da questi nodi verso nodi che restano
        self.legami.retain(|l| {
            !(l.origine == Some(id) || l.origine.is_some_and(|o| via.contains(&o))) || via.contains(&l.a) || via.contains(&l.b)
        });
    }

    fn rimuovi(&mut self, id: u32) {
        self.nodi.retain(|n| n.id != id);
        self.legami.retain(|l| l.a != id && l.b != id);
    }

    // ---------- movimento ----------

    fn passo(&mut self) {
        let ora = Instant::now();
        let dt = (ora - self.ultimo).as_secs_f32().clamp(0.001, 0.033);
        self.ultimo = ora;
        let t = (ora - self.inizio).as_secs_f32();
        let s = self.s;
        self.comparsa = (self.comparsa + dt / 0.25).min(1.0);

        let n = self.nodi.len();
        let mut fx = vec![0.0f32; n];
        let mut fy = vec![0.0f32; n];

        // si respingono (i cerchi grandi di più)
        let k_rep = 900_000.0 * s * s;
        for i in 0..n {
            for j in (i + 1)..n {
                let (a, b) = (&self.nodi[i], &self.nodi[j]);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let d2 = (dx * dx + dy * dy).max(100.0 * s * s);
                let d = d2.sqrt();
                let f = k_rep * (1.0 + (a.rv + b.rv) / (25.0 * s)) / d2;
                let (ux, uy) = (dx / d, dy / d);
                fx[i] -= f * ux;
                fy[i] -= f * uy;
                fx[j] += f * ux;
                fy[j] += f * uy;
            }
        }
        // le linee fanno da molle (lunghezza = distanza tra i bordi)
        for l in &self.legami {
            let (Some(i), Some(j)) =
                (self.nodi.iter().position(|x| x.id == l.a), self.nodi.iter().position(|x| x.id == l.b))
            else {
                continue;
            };
            let (a, b) = (&self.nodi[i], &self.nodi[j]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            let k = if l.debole { 6.0 } else { 14.0 };
            let f = k * (d - (l.lunghezza + a.rv + b.rv));
            let (ux, uy) = (dx / d, dy / d);
            fx[i] += f * ux;
            fy[i] += f * uy;
            fx[j] -= f * ux;
            fy[j] -= f * uy;
        }

        let raggi: Vec<f32> = self.nodi.iter().map(|nd| self.raggio(nd)).collect();
        let anim = self.imp.animazione;
        let vel = VELOCITA[self.imp.velocita.min(2)].2;
        let durata = match anim {
            ELASTICA => 0.9,
            MORBIDA => 0.7,
            DISSOLVENZA => 0.5,
            _ => 0.55,
        };
        let galleggia = self.imp.galleggia;
        let (cx, cy) = (self.l / 2.0, self.h / 2.0);
        let margine = 60.0 * s;
        let mut finiti = Vec::new();
        for (i, nd) in self.nodi.iter_mut().enumerate() {
            nd.nascita = (nd.nascita + dt * vel / durata).min(1.0);
            nd.rv += (raggi[i] - nd.rv) * (dt * 9.0).min(1.0);
            if let Some(m) = nd.morte.as_mut() {
                *m = if anim == NESSUNA { 1.0 } else { *m + dt * vel / 0.3 };
                if *m >= 1.0 {
                    finiti.push(nd.id);
                }
            }
            let bersaglio = if nd.basso { 0.2 } else { 1.0 };
            nd.luce += (bersaglio - nd.luce) * (dt * 10.0).min(1.0);
            if nd.fisso {
                continue;
            }
            // leggera attrazione verso il centro + deriva lenta (il "galleggiare")
            let deriva = if galleggia { 18.0 * s } else { 0.0 };
            fx[i] += (cx - nd.x) * 0.3 + (t * 0.6 + nd.fase).sin() * deriva;
            fy[i] += (cy - nd.y) * 0.3 + (t * 0.45 + nd.fase * 1.7).cos() * deriva;
            nd.vx = (nd.vx + fx[i] * dt) * (-3.2 * dt).exp();
            nd.vy = (nd.vy + fy[i] * dt) * (-3.2 * dt).exp();
            let v = (nd.vx * nd.vx + nd.vy * nd.vy).sqrt();
            let vmax = 1400.0 * s;
            if v > vmax {
                nd.vx *= vmax / v;
                nd.vy *= vmax / v;
            }
            nd.x = (nd.x + nd.vx * dt).clamp(margine * 2.0, self.l - margine * 2.0);
            nd.y = (nd.y + nd.vy * dt).clamp(margine * 1.6, self.h - margine * 1.8);
        }
        for id in finiti {
            self.rimuovi(id);
        }
    }

    /// Nodi collegati a quello sotto il mouse (lui compreso).
    fn vicini(&self, id: u32) -> HashSet<u32> {
        let mut v: HashSet<u32> = HashSet::from([id]);
        // la catena delle cartelle superiori si accende tutta insieme alla sua cartella
        let in_catena = self.catena_di == Some(id) || self.nodo(id).is_some_and(|n| n.tipo == Tipo::Genitore);
        if in_catena {
            v.extend(self.catena_di);
            v.extend(self.nodi.iter().filter(|n| n.tipo == Tipo::Genitore && n.morte.is_none()).map(|n| n.id));
        }
        for l in &self.legami {
            if l.a == id {
                v.insert(l.b);
            }
            if l.b == id {
                v.insert(l.a);
            }
        }
        v
    }

    fn aggiorna_luci(&mut self) {
        let vicini = self.sopra.map(|id| self.vicini(id));
        for n in self.nodi.iter_mut() {
            n.basso = vicini.as_ref().is_some_and(|v| !v.contains(&n.id));
        }
    }

    /// Posizione disegnata (i nodi fermi galleggiano un poco sul posto).
    fn pos(&self, n: &Nodo) -> (f32, f32) {
        if self.imp.galleggia && n.fisso && self.trascina.as_ref().is_none_or(|t| t.id != n.id) {
            let t = (self.ultimo - self.inizio).as_secs_f32();
            (n.x + (t * 0.9 + n.fase).sin() * 2.5 * self.s, n.y + (t * 0.7 + n.fase).cos() * 2.5 * self.s)
        } else {
            (n.x, n.y)
        }
    }

    /// Grandezza del nodo mentre compare o sparisce (0 = invisibile, 1 = normale).
    fn scala(&self, n: &Nodo) -> f32 {
        if n.nascita <= 0.0 {
            return 0.0;
        }
        let nasce = match self.imp.animazione {
            RIMBALZO => ease_out_back(n.nascita),
            MORBIDA => ease_out_cubic(n.nascita),
            ELASTICA => ease_out_elastic(n.nascita),
            _ => 1.0, // dissolvenza e nessuna: grandezza piena subito
        };
        let muore = n.morte.map(|m| 1.0 - m.clamp(0.0, 1.0)).unwrap_or(1.0);
        nasce * if self.imp.animazione == DISSOLVENZA { 1.0 } else { muore }
    }

    /// Opacità del nodo mentre compare o sparisce.
    fn opacita(&self, n: &Nodo) -> f32 {
        if self.imp.animazione != DISSOLVENZA {
            return 1.0;
        }
        let muore = n.morte.map(|m| 1.0 - m.clamp(0.0, 1.0)).unwrap_or(1.0);
        ease_out_cubic(n.nascita.max(0.0)) * muore
    }

    /// Da che parte scrivere il nome di un pallino: lontano dal nodo a cui è attaccato.
    fn nome_a_destra(&self, n: &Nodo) -> bool {
        let altro = self
            .legami
            .iter()
            .find_map(|l| if l.b == n.id { Some(l.a) } else if l.a == n.id { Some(l.b) } else { None })
            .and_then(|id| self.nodo(id));
        altro.is_none_or(|a| n.x >= a.x)
    }

    fn sotto(&self, n: &Nodo, x: f32, y: f32) -> bool {
        let (nx, ny) = self.pos(n);
        let r = (n.rv + 6.0 * self.s).max(13.0 * self.s);
        (x - nx).powi(2) + (y - ny).powi(2) <= r * r
    }

    fn colpito(&self, x: f32, y: f32) -> Option<u32> {
        self.nodi.iter().rev().filter(|n| n.morte.is_none()).find(|n| self.sotto(n, x, y)).map(|n| n.id)
    }

    /// true se (x, y) cade sul nodo `id` (anche se altri nodi gli stanno sopra)
    fn colpito_nodo(&self, id: u32, x: f32, y: f32) -> bool {
        self.nodo(id).is_some_and(|n| n.morte.is_none() && self.sotto(n, x, y))
    }

    fn apri(&mut self, id: u32) {
        let Some(n) = self.nodo(id) else { return };
        if matches!(n.tipo, Tipo::Altri | Tipo::Centro) {
            return;
        }
        let percorso = n.percorso.clone();
        // cartella sparita dopo l'ultima mappa (su un disco locale): lo dice e la mappa resta aperta
        if !cerca::ancora_li(&percorso) {
            self.avviso = Some((
                format!("{}: {}", etichetta(&percorso), t("non c'è più (spostata o cancellata)", "no longer exists (moved or deleted)")),
                Instant::now(),
            ));
            return;
        }
        // ShellExecute riesce solo se restituisce un valore maggiore di 32
        let esito = unsafe {
            ShellExecuteW(None, w!("open"), &HSTRING::from(percorso.as_str()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        };
        if esito.0 as isize <= 32 {
            self.avviso = Some((
                format!("{}: {}", etichetta(&percorso), t("non si apre (disco di rete spento?)", "cannot be opened (network drive off?)")),
                Instant::now(),
            ));
            return;
        }
        if self.imp.chiudi_dopo {
            self.nascondi();
        }
    }

    // ---------- disegno ----------

    /// false = disegno fallito (es. scheda video cambiata): la grafica va ricreata.
    fn disegna(&self) -> bool {
        let Some(g) = &self.g else { return true };
        let s = self.s;
        let st = self.st;
        let tutto = self.comparsa;
        let tema = self.tema();
        let opaco = 1.0 - self.imp.trasparenza as f32 / 100.0;
        // con l'acrilico lo sfondo è più leggero, così si vede la sfocatura
        let sfondo = rgba(tema.sfondo, if self.imp.acrilico { opaco * 0.55 } else { opaco });
        let tx = tema.testo;

        unsafe {
            let rt = &g.rt;
            let tinta = &g.tinta;
            let testo = |t: &str, f: &IDWriteTextFormat, r: D2D_RECT_F| {
                rt.DrawText(&wide(t), f, &r, tinta, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            };
            rt.BeginDraw();
            rt.Clear(Some(&sfondo));

            tinta.SetColor(&rgba(tx, 0.5 * tutto));
            testo("Folder Explorer", &g.testo_info, D2D_RECT_F { left: 52.0 * st, top: 40.0 * st, right: 400.0 * st, bottom: 64.0 * st });

            if self.nodi.is_empty() {
                tinta.SetColor(&rgba(tx, 0.8 * tutto));
                testo(
                    &if self.imp.radici().is_empty() {
                        t(
                            "Nessun disco scelto: tasto destro sull'icona vicino all'orologio → Opzioni",
                            "No drive chosen: right-click the icon next to the clock → Options",
                        )
                        .to_string()
                    } else if self.prefisso.is_empty() {
                        t("Scrivi l'inizio del nome di una cartella", "Type the beginning of a folder name").to_string()
                    } else if self.indice.totale() == 0 {
                        t(
                            "Sto leggendo i dischi per la prima volta: riprova tra qualche minuto",
                            "Reading your drives for the first time: try again in a few minutes",
                        )
                        .to_string()
                    } else {
                        format!("{} {}", t("Nessuna cartella che comincia con", "No folder starting with"), self.prefisso)
                    },
                    &g.testo_centro,
                    D2D_RECT_F { left: 0.0, top: self.h / 2.0 - 20.0 * st, right: self.l, bottom: self.h / 2.0 + 20.0 * st },
                );
            }

            // linee, da bordo a bordo, col colore del ramo
            for l in &self.legami {
                let (Some(a), Some(b)) = (self.nodo(l.a), self.nodo(l.b)) else { continue };
                let vis = self.scala(a).min(self.scala(b)).clamp(0.0, 1.0) * self.opacita(a).min(self.opacita(b));
                let (pa, pb) = (self.pos(a), self.pos(b));
                let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
                let d = (dx * dx + dy * dy).sqrt();
                let (ra, rb) = (a.rv * self.scala(a).max(0.0), b.rv * self.scala(b).max(0.0));
                if d <= ra + rb + 1.0 {
                    continue;
                }
                let (ux, uy) = (dx / d, dy / d);
                let acceso = self.sopra.is_some() && (self.sopra == Some(l.a) || self.sopra == Some(l.b));
                let alfa = if acceso { 0.95 } else if l.debole { 0.35 } else { 0.6 };
                tinta.SetColor(&rgba(b.colore, alfa * vis * a.luce.min(b.luce) * tutto));
                rt.DrawLine(
                    v2(pa.0 + ux * ra, pa.1 + uy * ra),
                    v2(pb.0 - ux * rb, pb.1 - uy * rb),
                    tinta,
                    if acceso { 2.0 * s } else { 1.3 * s },
                    None,
                );
            }

            // nodi
            for n in &self.nodi {
                let k = self.scala(n);
                if k <= 0.01 {
                    continue;
                }
                let (x, y) = self.pos(n);
                let r = n.rv * k;
                let sopra = self.sopra == Some(n.id);
                let o = n.luce * tutto * self.opacita(n);
                let c = n.colore;

                if r > 16.0 * s {
                    // cerchio grande: anello (o cerchio pieno), icona e nome, secondo lo stile del tema
                    let pieno = tema.stile == Stile::Pieno;
                    let interno = tema.interno;
                    if tema.stile == Stile::Neon {
                        for (dr, larg, alfa) in [(9.0, 7.0, 0.05), (5.0, 4.5, 0.12), (2.0, 2.5, 0.30)] {
                            let alfa = if sopra { alfa * 1.8 } else { alfa };
                            tinta.SetColor(&rgba(c, alfa * o));
                            rt.DrawEllipse(&cerchio(x, y, r + dr * s), tinta, larg * s, None);
                        }
                    }
                    if pieno {
                        tinta.SetColor(&rgba(c, o));
                        rt.FillEllipse(&cerchio(x, y, r), tinta);
                        if sopra {
                            tinta.SetColor(&rgba(tx, o));
                            rt.DrawEllipse(&cerchio(x, y, r + 4.0 * s), tinta, 2.0 * s, None);
                        }
                    } else {
                        tinta.SetColor(&rgba(interno, o));
                        rt.FillEllipse(&cerchio(x, y, r), tinta);
                        tinta.SetColor(&rgba(if sopra { tx } else { c }, o));
                        let spessore = match (tema.stile, n.tipo == Tipo::Centro) {
                            (Stile::Linea, _) => 1.8,
                            (_, true) => 3.0,
                            _ => 2.2,
                        };
                        rt.DrawEllipse(&cerchio(x, y, r), tinta, spessore * s, None);
                    }

                    if n.tipo == Tipo::Centro {
                        // le lettere scritte
                        let f = if n.etichetta.chars().count() <= 3 { &g.testo_lettera } else { &g.testo_lettera_piccola };
                        tinta.SetColor(&rgba(if pieno { interno } else { tx }, o));
                        testo(&n.etichetta, f, D2D_RECT_F { left: x - r * 0.9, top: y - r * 0.6, right: x + r * 0.9, bottom: y + r * 0.6 });
                        continue;
                    }
                    // fissata: pallino pieno in alto a destra
                    if self.fissata(&n.percorso) {
                        tinta.SetColor(&rgba(tx, o));
                        rt.FillEllipse(&cerchio(x + r * 0.72, y - r * 0.72, 5.5 * s), tinta);
                        tinta.SetColor(&rgba(c, o));
                        rt.DrawEllipse(&cerchio(x + r * 0.72, y - r * 0.72, 5.5 * s), tinta, 1.5 * s, None);
                    }

                    // icona cartella
                    let segno = if pieno { interno } else { c };
                    let u = r * 0.52;
                    let (ix, iy) = (x, y - r * 0.2);
                    tinta.SetColor(&rgba(segno, o));
                    let linguetta = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: ix - 0.5 * u, top: iy - 0.42 * u, right: ix - 0.05 * u, bottom: iy - 0.2 * u },
                        radiusX: 0.06 * u,
                        radiusY: 0.06 * u,
                    };
                    rt.DrawRoundedRectangle(&linguetta, tinta, 1.6 * s, None);
                    let corpo = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: ix - 0.5 * u, top: iy - 0.28 * u, right: ix + 0.5 * u, bottom: iy + 0.36 * u },
                        radiusX: 0.08 * u,
                        radiusY: 0.08 * u,
                    };
                    tinta.SetColor(&rgba(if pieno { c } else { interno }, o));
                    rt.FillRoundedRectangle(&corpo, tinta);
                    tinta.SetColor(&rgba(segno, o));
                    rt.DrawRoundedRectangle(&corpo, tinta, 1.6 * s, None);

                    // nome dentro il cerchio
                    let f = if n.tipo == Tipo::Centro { &g.testo_centro } else { &g.testo_grande };
                    tinta.SetColor(&rgba(if pieno { interno } else { tx }, o));
                    // sotto l'icona: una riga se ci sta, altrimenti due (il resto con "…")
                    let alto = (r * 0.78).min(2.0 * 19.0 * self.st);
                    let ty = y + r * 0.1;
                    testo(&n.etichetta, f, D2D_RECT_F { left: x - r * 0.8, top: ty, right: x + r * 0.8, bottom: ty + alto });
                } else {
                    // pallino in tinta unita, nome di fianco
                    tinta.SetColor(&rgba(c, o));
                    rt.FillEllipse(&cerchio(x, y, r), tinta);
                    if sopra {
                        tinta.SetColor(&rgba(tx, 0.9 * o));
                        rt.DrawEllipse(&cerchio(x, y, r + 4.0 * s), tinta, 1.5 * s, None);
                    }
                    let alfa = if sopra { 1.0 } else { 0.82 };
                    tinta.SetColor(&rgba(tx, alfa * o * k.min(1.0)));
                    let gap = r + 7.0 * s;
                    let larg = 240.0 * st;
                    if self.nome_a_destra(n) {
                        testo(&n.etichetta, &g.testo_dx, D2D_RECT_F { left: x + gap, top: y - 10.0 * st, right: x + gap + larg, bottom: y + 10.0 * st });
                    } else {
                        testo(&n.etichetta, &g.testo_sx, D2D_RECT_F { left: x - gap - larg, top: y - 10.0 * st, right: x - gap, bottom: y + 10.0 * st });
                    }
                }
            }

            // in basso: percorso del nodo sotto il mouse (o del centro) e istruzioni
            let info = self.sopra.and_then(|id| self.nodo(id)).or(self.nodi.first());
            let riga_info = D2D_RECT_F { left: 52.0 * st, top: self.h - 78.0 * st, right: self.l - 52.0 * st, bottom: self.h - 52.0 * st };
            if let Some((a, quando)) = self.avviso.as_ref().filter(|(_, q)| q.elapsed().as_secs_f32() < 2.5) {
                let svanisce = (2.5 - quando.elapsed().as_secs_f32()).min(1.0);
                tinta.SetColor(&colore(1.0, 0.78, 0.35, svanisce * tutto));
                testo(a, &g.testo_info, riga_info);
            } else if let Some(n) = info.filter(|n| n.tipo == Tipo::Centro) {
                let quante = self.nodi.iter().filter(|x| x.tipo == Tipo::Alternativa).count();
                tinta.SetColor(&rgba(tx, 0.85 * tutto));
                testo(
                    &format!(
                        "{quante} {} «{}»     ·     {}",
                        t("cartelle più usate che cominciano con", "most used folders starting with"),
                        n.etichetta,
                        t("scrivi altre lettere per restringere, Backspace per tornare indietro", "type more letters to narrow down, Backspace to go back")
                    ),
                    &g.testo_info,
                    riga_info,
                );
            } else if let Some(n) = info.filter(|n| n.tipo != Tipo::Altri) {
                let aperture = self.registro.get(&n.percorso.to_lowercase()).map(|v| v.conteggio).unwrap_or(0);
                tinta.SetColor(&rgba(tx, 0.85 * tutto));
                testo(
                    &format!("{}     ·     {} {} {}", n.percorso, t("aperta", "opened"), aperture, t("volte", "times")),
                    &g.testo_info,
                    D2D_RECT_F { left: 52.0 * st, top: self.h - 78.0 * st, right: self.l - 52.0 * st, bottom: self.h - 52.0 * st },
                );
            }
            tinta.SetColor(&rgba(tx, 0.5 * tutto));
            testo(
                &format!(
                    "{}     ·     {}     ·     {}     ·     {}     ·     {} {}: {}",
                    t("clic: apri il ramo", "click: open the branch"),
                    t("doppio clic: apri la cartella", "double-click: open the folder"),
                    t("tasto destro: fissa", "right-click: pin"),
                    t("trascina: sposta", "drag: move"),
                    t("lascia", "release"),
                    tasti::nome(),
                    t("chiudi", "close")
                ),
                &g.testo_info,
                D2D_RECT_F { left: 52.0 * st, top: self.h - 48.0 * st, right: self.l - 52.0 * st, bottom: self.h - 22.0 * st },
            );

            rt.EndDraw(None, None).is_ok()
        }
    }
}

/// Sfondo sfocato di Windows dietro la finestra (funzione non documentata di user32, usata da molti programmi).
/// tinta = AABBGGRR
fn acrilico(hwnd: HWND, acceso: bool, tinta: u32) {
    #[repr(C)]
    struct Accento {
        stato: u32,
        flag: u32,
        colore: u32,
        animazione: u32,
    }
    #[repr(C)]
    struct Dati {
        attributo: u32,
        dati: *mut Accento,
        dimensione: usize,
    }
    type Funzione = unsafe extern "system" fn(HWND, *mut Dati) -> i32;
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
        let f: Funzione = std::mem::transmute(f);
        // 4 = ACCENT_ENABLE_ACRYLICBLURBEHIND, 0 = spento; 19 = WCA_ACCENT_POLICY
        let mut a = Accento { stato: if acceso { 4 } else { 0 }, flag: 2, colore: tinta, animazione: 0 };
        let mut d = Dati { attributo: 19, dati: &mut a, dimensione: size_of::<Accento>() };
        f(hwnd, &mut d);
    }
}

/// Come esce una cartella nuova dal nodo padre, secondo l'animazione scelta.
fn spinta(n: &mut Nodo, angolo: f32, ordine: usize, anim: usize, s: f32) {
    let (forza, ritardo) = match anim {
        ELASTICA => (1700.0, 0.015),
        MORBIDA => (450.0, 0.04),
        DISSOLVENZA => (0.0, 0.03),
        NESSUNA => (0.0, 0.0),
        _ => (900.0, 0.025),
    };
    n.vx = angolo.cos() * forza;
    n.vy = angolo.sin() * forza;
    if anim == DISSOLVENZA || anim == NESSUNA {
        // compare già vicino al suo posto
        n.x += angolo.cos() * 110.0 * s;
        n.y += angolo.sin() * 110.0 * s;
    }
    n.nascita = if anim == NESSUNA { 1.0 } else { -(ordine as f32) * ritardo }; // escono una dopo l'altra
}

fn ridisegna(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn xy(lparam: LPARAM) -> (f32, f32) {
    ((lparam.0 & 0xffff) as i16 as f32, ((lparam.0 >> 16) & 0xffff) as i16 as f32)
}

unsafe extern "system" fn finestra(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let gestito = STATO.with(|st| {
        // SetWindowPos/ShowWindow mandano messaggi subito, mentre lo stato è già in uso:
        // quelli vanno a Windows così come sono
        let Ok(mut st) = st.try_borrow_mut() else { return None };
        let Some(st) = st.as_mut() else { return None };
        match msg {
            MSG_LETTERA | MSG_INDIETRO => {
                let l = char::from_u32(wparam.0 as u32).unwrap_or('?');
                st.registro = uso::carica(); // aperture aggiornate dal registro d'uso
                // indice rifatto in sottofondo dopo una mappa nuova (qui non si aspetta mai)
                if let Some(nuovo) = crate::sfondo::INDICE_NUOVO.lock().ok().and_then(|mut i| i.take()) {
                    st.indice = nuovo;
                }
                // cartelle aperte da poco, non ancora nelle mappe
                st.indice.aggiungi_registro(&st.registro);
                if !st.visibile() {
                    st.mostra();
                    st.prefisso.clear(); // mappa appena aperta: si ricomincia a scrivere
                }
                if msg == MSG_INDIETRO {
                    st.prefisso.pop();
                } else if st.prefisso.chars().count() < 30 {
                    st.prefisso.push(l);
                }
                st.cerca_prefisso();
                ridisegna(hwnd);
                Some(LRESULT(0))
            }
            MSG_FIGLI => {
                st.figli_arrivati(wparam.0 as u64);
                ridisegna(hwnd);
                Some(LRESULT(0))
            }
            MSG_RILASCIO => {
                st.nascondi();
                Some(LRESULT(0))
            }
            WM_TIMER => {
                st.passo();
                ridisegna(hwnd);
                Some(LRESULT(0))
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe { BeginPaint(hwnd, &mut ps) };
                if !st.disegna() && st.crea_grafica().is_ok() {
                    ridisegna(hwnd);
                }
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                let (x, y) = xy(lparam);
                let s = st.s;
                if let Some(t) = st.trascina.as_mut() {
                    if !t.mosso && ((x - t.x0).powi(2) + (y - t.y0).powi(2)) > (6.0 * s).powi(2) {
                        t.mosso = true;
                    }
                    if t.mosso {
                        let id = t.id;
                        if let Some(n) = st.nodo_mut(id) {
                            n.x = x;
                            n.y = y;
                            n.vx = 0.0;
                            n.vy = 0.0;
                            n.fisso = true;
                        }
                    }
                } else {
                    let nuovo = st.colpito(x, y);
                    if nuovo != st.sopra {
                        st.sopra = nuovo;
                        if let Some(id) = nuovo.filter(|&id| st.nodo(id).is_some_and(|n| n.tipo == Tipo::Alternativa)) {
                            st.mostra_catena(id);
                        }
                        st.aggiorna_luci();
                    }
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN => {
                let (x, y) = xy(lparam);
                if let Some(id) = st.colpito(x, y) {
                    st.trascina = Some(Trascina { id, x0: x, y0: y, mosso: false });
                    unsafe { SetCapture(hwnd) };
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                if let Some(t) = st.trascina.take() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    if !t.mosso {
                        st.ultimo_clic = Some(t.id);
                        st.espandi(t.id);
                        st.aggiorna_luci();
                    }
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONDBLCLK => {
                let (x, y) = xy(lparam);
                // le sottocartelle uscite col primo clic nascono sopra il nodo: vale il nodo del primo clic
                let primo = st.ultimo_clic.filter(|&id| st.colpito_nodo(id, x, y));
                if let Some(id) = primo.or_else(|| st.colpito(x, y)) {
                    // il primo clic del doppio clic aveva aperto o chiuso il ramo: si rimette com'era
                    if st.ultimo_clic.take() == Some(id) && st.nodo(id).is_some_and(|n| n.tipo != Tipo::Altri) {
                        st.espandi(id);
                    }
                    st.apri(id);
                }
                Some(LRESULT(0))
            }
            WM_RBUTTONUP => {
                let (x, y) = xy(lparam);
                if let Some(id) = st.colpito(x, y) {
                    st.fissa(id);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
            _ => None,
        }
    });
    gestito.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
}

pub fn avvia() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let ist = GetModuleHandleW(None)?;
        let classe = w!("FolderExplorerDiagramma");
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(finestra),
            hInstance: ist.into(),
            lpszClassName: classe,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            classe,
            w!("Folder Explorer"),
            WS_POPUP,
            0,
            0,
            100,
            100,
            None,
            None,
            Some(ist.into()),
            None,
        )?;
        // tutta la finestra diventa "vetro": la trasparenza la decide ogni pixel disegnato
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        DwmExtendFrameIntoClientArea(hwnd, &m)?;
        // lingua e tasto prima dell'icona e del Benvenuto, che li mostrano
        tasti::imposta(impostazioni::leggi().tasto);
        crate::testi::imposta_inglese(impostazioni::leggi().inglese);
        crate::vassoio::avvia()?;
        if !crate::impostazioni::leggi().configurato {
            crate::benvenuto::apri(); // primo avvio su questo PC
        }

        let t = Instant::now();
        let registro = uso::carica();
        let indice = cerca::carica(&registro);
        println!(
            "{} cartelle caricate in {:.0} ms. Tieni Bloc Maiusc + lettera (Ctrl+C per uscire).",
            indice.totale(),
            t.elapsed().as_secs_f64() * 1000.0
        );
        STATO.with(|s| {
            *s.borrow_mut() = Some(Stato {
                hwnd,
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                g: None,
                indice,
                registro,
                prefisso: String::new(),
                catena_di: None,
                fissate: crate::fissate::carica(),
                nodi: Vec::new(),
                legami: Vec::new(),
                prossimo_id: 1,
                sopra: None,
                trascina: None,
                inizio: Instant::now(),
                ultimo: Instant::now(),
                comparsa: 0.0,
                imp: impostazioni::leggi(),
                avviso: None,
                ultimo_clic: None,
                attese: Default::default(),
                ultima_richiesta: Default::default(),
                prossima_richiesta: 0,
                giro: 0,
                l: 0.0,
                h: 0.0,
                s: 1.0,
                st: 1.0,
            });
            windows::core::Result::Ok(())
        })?;

        // i tasti arrivano da un altro thread: li giro alla finestra come messaggi
        let rx = tasti::avvia();
        let h = hwnd.0 as isize;
        std::thread::spawn(move || {
            for e in rx {
                let (m, wp) = match e {
                    tasti::Evento::Lettera(c) => (MSG_LETTERA, c as usize),
                    tasti::Evento::Indietro => (MSG_INDIETRO, 0),
                    tasti::Evento::Rilascio => (MSG_RILASCIO, 0),
                };
                let _ = PostMessageW(Some(HWND(h as *mut _)), m, WPARAM(wp), LPARAM(0));
            }
        });

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        crate::vassoio::chiudi();
    }
    Ok(())
}
