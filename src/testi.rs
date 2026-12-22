// Lingua dei testi: italiano o inglese (si sceglie nelle Opzioni; di serie quella di Windows).

use std::sync::atomic::{AtomicBool, Ordering};

static INGLESE: AtomicBool = AtomicBool::new(false);

pub fn imposta_inglese(si: bool) {
    INGLESE.store(si, Ordering::SeqCst);
}

pub fn inglese() -> bool {
    INGLESE.load(Ordering::SeqCst)
}

/// Il testo nella lingua scelta.
pub fn t(it: &'static str, en: &'static str) -> &'static str {
    if inglese() { en } else { it }
}

/// true se Windows non è in italiano.
pub fn windows_in_inglese() -> bool {
    // 0x10 = LANG_ITALIAN
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff != 0x10 }
}
