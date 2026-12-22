// I 10 temi di colore (anteprima in ../anteprima_temi.html).

pub type Rgb = (f32, f32, f32);

#[derive(Clone, Copy, PartialEq)]
pub enum Stile {
    /// cerchio scuro con anello luminoso e alone
    Neon,
    /// cerchio pieno del colore, icona e nome scuri
    Pieno,
    /// solo anello sottile, niente alone
    Linea,
}

pub struct Tema {
    pub nome: &'static str,
    pub nome_en: &'static str,
    pub sfondo: Rgb,
    pub testo: Rgb,
    pub interno: Rgb,
    pub centro: Rgb,
    pub genitori: Rgb,
    pub rami: [Rgb; 6],
    pub stile: Stile,
}

/// "#rrggbb" scritto come numero 0xrrggbb
const fn c(x: u32) -> Rgb {
    (((x >> 16) & 0xff) as f32 / 255.0, ((x >> 8) & 0xff) as f32 / 255.0, (x & 0xff) as f32 / 255.0)
}

impl Tema {
    /// Nome nella lingua scelta.
    pub fn nome(&self) -> &'static str {
        crate::testi::t(self.nome, self.nome_en)
    }
}

pub const TEMI: [Tema; 10] = [
    Tema {
        nome: "Neon",
        nome_en: "Neon",
        sfondo: c(0x000000),
        testo: c(0xeef2ff),
        interno: c(0x05070c),
        centro: c(0x4094ff),
        genitori: c(0xb8bccb),
        rami: [c(0xb373ff), c(0x1ad9b8), c(0xff941f), c(0x9eeb2e), c(0xff529e), c(0xfad638)],
        stile: Stile::Neon,
    },
    Tema {
        nome: "Carta",
        nome_en: "Paper",
        sfondo: c(0xf3ede2),
        testo: c(0x2b2722),
        interno: c(0xfbf8f2),
        centro: c(0x2f4d6b),
        genitori: c(0x8f877a),
        rami: [c(0xb5532f), c(0x6b7a2e), c(0xc28a1e), c(0x4f7f86), c(0x7d4a73), c(0x9c6b3f)],
        stile: Stile::Linea,
    },
    Tema {
        nome: "Terminale",
        nome_en: "Terminal",
        sfondo: c(0x020a04),
        testo: c(0x8dffa8),
        interno: c(0x020a04),
        centro: c(0x39ff6a),
        genitori: c(0x2f7a43),
        rami: [c(0x7dff9a), c(0x22c55e), c(0xb6ffc8), c(0x16a34a), c(0x5eead4), c(0xa3e635)],
        stile: Stile::Neon,
    },
    Tema {
        nome: "Oceano",
        nome_en: "Ocean",
        sfondo: c(0x04182c),
        testo: c(0xdff4ff),
        interno: c(0x06213b),
        centro: c(0xe6faff),
        genitori: c(0x5f86a6),
        rami: [c(0x38bdf8), c(0x2dd4bf), c(0x818cf8), c(0x22d3ee), c(0x60a5fa), c(0xa5f3fc)],
        stile: Stile::Pieno,
    },
    Tema {
        nome: "Nord",
        nome_en: "Nord",
        sfondo: c(0x2e3440),
        testo: c(0xeceff4),
        interno: c(0x3b4252),
        centro: c(0x88c0d0),
        genitori: c(0x8a94a7),
        rami: [c(0xb48ead), c(0xa3be8c), c(0xebcb8b), c(0xd08770), c(0x81a1c1), c(0x8fbcbb)],
        stile: Stile::Linea,
    },
    Tema {
        nome: "Sakura",
        nome_en: "Sakura",
        sfondo: c(0xfdf0f3),
        testo: c(0x4a2338),
        interno: c(0xffffff),
        centro: c(0xe0457b),
        genitori: c(0xb9a0ab),
        rami: [c(0xf472b6), c(0x84a98c), c(0xe5989b), c(0xb5838d), c(0x6d9773), c(0xf4a259)],
        stile: Stile::Pieno,
    },
    Tema {
        nome: "Brace",
        nome_en: "Ember",
        sfondo: c(0x0c0503),
        testo: c(0xffe8d6),
        interno: c(0x140804),
        centro: c(0xff5a1f),
        genitori: c(0x7a5243),
        rami: [c(0xff2d2d), c(0xff8c1a), c(0xffc233), c(0xe8590c), c(0xff6b6b), c(0xffd8a8)],
        stile: Stile::Neon,
    },
    Tema {
        nome: "Bosco",
        nome_en: "Forest",
        sfondo: c(0x0e1a12),
        testo: c(0xe3ecd9),
        interno: c(0x13241a),
        centro: c(0xd9a441),
        genitori: c(0x6f7f63),
        rami: [c(0x8fbf5a), c(0xc97b3d), c(0xa3b18a), c(0x6aa38a), c(0xd6c38b), c(0x9c6644)],
        stile: Stile::Pieno,
    },
    Tema {
        nome: "Cyberpunk",
        nome_en: "Cyberpunk",
        sfondo: c(0x0b0018),
        testo: c(0xfdf4ff),
        interno: c(0x14002a),
        centro: c(0xff2bd6),
        genitori: c(0x7d5ba6),
        rami: [c(0xfff200), c(0x00f0ff), c(0xff6a00), c(0xa855f7), c(0x39ff14), c(0xff3864)],
        stile: Stile::Neon,
    },
    Tema {
        nome: "Bianco e nero",
        nome_en: "Black & white",
        sfondo: c(0x0d0d0d),
        testo: c(0xf2f2f2),
        interno: c(0x0d0d0d),
        centro: c(0xffffff),
        genitori: c(0x6b6b6b),
        rami: [c(0xd9d9d9), c(0xbdbdbd), c(0xa3a3a3), c(0xe8e8e8), c(0xc4c4c4), c(0x9a9a9a)],
        stile: Stile::Linea,
    },
];
