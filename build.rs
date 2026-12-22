// Prima della compilazione:
//  - inserisce nell'exe il "manifesto" per i controlli moderni di Windows (finestre Opzioni e Benvenuto);
//  - converte assets/icon.ico in una risorsa di Windows (.res) e la passa al linker:
//    è l'icona dell'exe, delle finestre e dell'icona vicino all'orologio (risorsa numero 1).
// Niente librerie esterne: il formato .res è scritto qui a mano.

use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
    );

    println!("cargo:rerun-if-changed=assets/icon.ico");
    let ico = std::fs::read("assets/icon.ico").expect("manca assets/icon.ico");
    let res = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icona.res");
    std::fs::write(&res, da_ico_a_res(&ico)).unwrap();
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

fn u16_le(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_le(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Una voce del file .res con tipo e nome numerici.
fn voce(out: &mut Vec<u8>, tipo: u16, nome: u16, flag: u16, dati: &[u8]) {
    out.extend((dati.len() as u32).to_le_bytes()); // DataSize
    out.extend(32u32.to_le_bytes()); // HeaderSize
    out.extend([0xFF, 0xFF]);
    out.extend(tipo.to_le_bytes());
    out.extend([0xFF, 0xFF]);
    out.extend(nome.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // DataVersion
    out.extend(flag.to_le_bytes()); // MemoryFlags
    out.extend(0u16.to_le_bytes()); // LanguageId (neutro)
    out.extend(0u32.to_le_bytes()); // Version
    out.extend(0u32.to_le_bytes()); // Characteristics
    out.extend(dati);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn da_ico_a_res(ico: &[u8]) -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let n = u16_le(ico, 4) as usize;
    let mut out = Vec::new();
    voce(&mut out, 0, 0, 0, &[]); // voce vuota iniziale, obbligatoria
    let mut gruppo = Vec::new();
    gruppo.extend(0u16.to_le_bytes());
    gruppo.extend(1u16.to_le_bytes());
    gruppo.extend((n as u16).to_le_bytes());
    for i in 0..n {
        let e = 6 + i * 16;
        let (dim, pos) = (u32_le(ico, e + 8) as usize, u32_le(ico, e + 12) as usize);
        voce(&mut out, RT_ICON, (i + 1) as u16, 0x1010, &ico[pos..pos + dim]);
        gruppo.extend(&ico[e..e + 12]); // larghezza, altezza, colori, riservato, piani, bit, byte
        gruppo.extend(((i + 1) as u16).to_le_bytes());
    }
    voce(&mut out, RT_GROUP_ICON, 1, 0x1030, &gruppo);
    out
}
