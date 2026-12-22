// Folder Explorer
//   folder_explorer               -> programma normale: icona vicino all'orologio, Bloc Maiusc + lettera
// Comandi da terminale (per prove):
//   folder_explorer scan C:\ D:\   -> rifà subito la mappa di quei dischi
//   folder_explorer watch          -> registro d'uso (cartelle aperte in Esplora risorse)
//   folder_explorer top MDL        -> per ogni lettera: la cartella al centro + le altre 5
//   folder_explorer keys           -> prova del tasto Bloc Maiusc + lettera

// niente finestra nera quando si apre con doppio clic
#![windows_subsystem = "windows"]

mod aggiorna;
mod albero;
mod benvenuto;
mod cerca;
mod diagramma;
mod fissate;
mod impostazioni;
mod scan;
mod sfondo;
mod tasti;
mod temi;
mod testi;
mod vassoio;
mod uso;

use std::path::PathBuf;

/// %LOCALAPPDATA%\FolderExplorer (la crea se manca)
pub fn cartella_dati() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    let d = PathBuf::from(base).join("FolderExplorer");
    std::fs::create_dir_all(&d).expect("impossibile creare la cartella dei dati");
    d
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        // comandi da terminale: scrivono nella finestra da cui sono stati lanciati
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS);
        }
    }
    match args.first().map(String::as_str) {
        Some("scan") if args.len() > 1 => scan::esegui(&args[1..]),
        Some("watch") => {
            if let Err(e) = uso::osserva() {
                eprintln!("Errore: {e}");
            }
        }
        Some("top") if args.len() > 1 => {
            let t = std::time::Instant::now();
            let registro = uso::carica();
            let indice = cerca::carica(&registro);
            let caricamento = t.elapsed();
            for lettera in args[1].chars() {
                let t = std::time::Instant::now();
                let risultati = indice.cerca(&registro, &lettera.to_string(), 6, &[]);
                let ricerca = t.elapsed();
                println!("\n[{}]  ricerca in {:.2} ms", lettera.to_uppercase(), ricerca.as_secs_f64() * 1000.0);
                for (i, (p, c)) in risultati.iter().enumerate() {
                    let segno = if i == 0 { "CENTRO" } else { "      " };
                    println!("  {segno} {c:>4}  {:<30} {p}", cerca::nome(p));
                }
            }
            println!(
                "\n{} cartelle caricate in {:.0} ms",
                indice.totale(),
                caricamento.as_secs_f64() * 1000.0
            );
        }
        None | Some("diagramma") => {
            if gia_in_funzione() {
                return;
            }
            sfondo::avvia();
            aggiorna::avvia();
            if let Err(e) = diagramma::avvia() {
                let testo = windows::core::HSTRING::from(format!("{}\n{e}", testi::t("Folder Explorer non è partito:", "Folder Explorer could not start:")));
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        None,
                        &testo,
                        windows::core::w!("Folder Explorer"),
                        windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
                    );
                }
            }
        }
        Some("keys") => {
            let registro = uso::carica();
            let indice = cerca::carica(&registro);
            println!("Tieni premuto Bloc Maiusc e premi una lettera (Ctrl+C per uscire).");
            for evento in tasti::avvia() {
                match evento {
                    tasti::Evento::Lettera(l) => {
                        println!("\n[{l}]");
                        for (i, (p, c)) in indice.cerca(&registro, &l.to_string(), 6, &[]).iter().enumerate() {
                            let segno = if i == 0 { "CENTRO" } else { "      " };
                            println!("  {segno} {c:>4}  {p}");
                        }
                    }
                    tasti::Evento::Indietro => println!("(Backspace)"),
                    tasti::Evento::Rilascio => println!("(Bloc Maiusc lasciato: chiudo)"),
                }
            }
        }
        _ => {
            eprintln!(
                "Uso:\n  folder_explorer scan C:\\ D:\\ ...\n  folder_explorer watch\n  folder_explorer top M\n  folder_explorer keys"
            );
            std::process::exit(1);
        }
    }
}

/// true = c'è già un Folder Explorer acceso (lo dice e non ne apre un secondo)
fn gia_in_funzione() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MessageBoxW};
    use windows::core::w;
    unsafe {
        // resta aperto finché il programma è acceso
        let m = CreateMutexW(None, true, w!("Local\\FolderExplorer_una_sola_copia"));
        if m.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS {
            testi::imposta_inglese(impostazioni::leggi().inglese);
            MessageBoxW(
                None,
                &windows::core::HSTRING::from(testi::t(
                    "Folder Explorer è già acceso: trovi la sua icona vicino all'orologio.",
                    "Folder Explorer is already running: its icon is next to the clock.",
                )),
                w!("Folder Explorer"),
                MB_ICONINFORMATION,
            );
            return true;
        }
        std::mem::forget(m);
    }
    false
}
