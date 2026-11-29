//! Für Funktionen aus C-Bibliotheken (`VON DRAUSSN` im eigenen Programm) und für
//! `BRAUCH speicha OIDA`.
//!
//! Eine C-Funktion kennt die Texte von OIDA nicht: Sie will einen Zeiger auf Bytes, die mit
//! einer 0 enden. Der erzeugte Code macht darum vor dem Aufruf aus jedem Text eine solche
//! Kopie ([`oida_c_text`]) und gibt sie danach wieder frei ([`oida_c_frei`]); aus einem
//! zurückgegebenen Zeiger wird ein neuer Text ([`oida_c_text_lesen`]), das Original gehört
//! weiter der Bibliothek.
//!
//! Speicher, den OIDA für C holt, kommt von `malloc`: So kann ihn auch die C-Bibliothek
//! freigeben, und umgekehrt. Eine Adresse ist in OIDA eine gewöhnliche `ZOI`.

use super::{TextKopf, abbruch_ohne_zeile, bytes, neuer_text};
use std::ffi::{CStr, c_char, c_void};

unsafe extern "C" {
    fn malloc(bytes: usize) -> *mut c_void;
    fn calloc(anzahl: usize, bytes: usize) -> *mut c_void;
    fn free(speicher: *mut c_void);
}

fn c_kopie(inhalt: &[u8]) -> *mut c_char {
    // Ein 0-Byte mitten im Text wäre für C das Ende: Dort wird abgeschnitten.
    let laenge = inhalt.iter().position(|b| *b == 0).unwrap_or(inhalt.len());
    unsafe {
        let ziel = malloc(laenge + 1).cast::<u8>();
        if ziel.is_null() {
            abbruch_ohne_zeile("Da Speicha is aus.");
        }
        std::ptr::copy_nonoverlapping(inhalt.as_ptr(), ziel, laenge);
        *ziel.add(laenge) = 0;
        ziel.cast()
    }
}

/// Der Text als Kopie für C, mit einer 0 am Ende. Wer sie holt, gibt sie mit [`oida_c_frei`] frei.
///
/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_c_text(text: *const TextKopf) -> *mut c_char {
    c_kopie(unsafe { bytes(text) })
}

/// # Safety
/// `speicher` muss von `malloc` stammen (oder null sein) und darf danach nicht mehr verwendet werden.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_c_frei(speicher: *mut c_char) {
    unsafe { free(speicher.cast()) };
}

fn text_von(zeiger: *const c_char) -> *mut TextKopf {
    // C verspricht kein UTF-8; was keines ist, wird zu Ersatzzeichen.
    let inhalt = unsafe { CStr::from_ptr(zeiger) }.to_string_lossy();
    neuer_text(inhalt.as_bytes())
}

/// Ein Text, den eine C-Funktion zurückgibt, als neuer Text von OIDA. Null bleibt null (`NIX`).
///
/// # Safety
/// `zeiger` muss null sein oder auf Bytes zeigen, die mit einer 0 enden.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_c_text_lesen(zeiger: *const c_char) -> *mut TextKopf {
    if zeiger.is_null() { std::ptr::null_mut() } else { text_von(zeiger) }
}

/// Wie [`oida_c_text_lesen`], aber aus null wird der leere Text.
///
/// # Safety
/// Wie bei [`oida_c_text_lesen`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_c_text_lesen_leer(zeiger: *const c_char) -> *mut TextKopf {
    if zeiger.is_null() { neuer_text(b"") } else { text_von(zeiger) }
}

// ------------------------------------------------------------ BRAUCH speicha

fn adresse(adresse: i64, wofuer: &str) -> *mut u8 {
    if adresse == 0 {
        abbruch_ohne_zeile(&format!("{wofuer}: De Adress is 0, durt is ka Speicha."));
    }
    adresse as usize as *mut u8
}

/// So viele Bytes Speicher, alle 0. Freigeben mit [`oida_sp_frei`] (oder mit `free` in C).
#[unsafe(no_mangle)]
pub extern "C" fn oida_sp_hol(bytes: i64) -> i64 {
    if bytes <= 0 {
        abbruch_ohne_zeile(&format!("hol_speicha: {bytes} Bytes kaun ma ned hoin, es muass mindestens ans sei."));
    }
    let speicher = unsafe { calloc(1, bytes as usize) }.cast::<u8>();
    if speicher.is_null() {
        abbruch_ohne_zeile("Da Speicha is aus.");
    }
    speicher as usize as i64
}

/// # Safety
/// `adresse` muss 0 sein oder von `malloc` stammen und darf danach nicht mehr verwendet werden.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_frei(adresse: i64) {
    unsafe { free(adresse as usize as *mut c_void) };
}

/// Eine ganze Zahl lesen: `bytes` ist 1, 2, 4 oder 8; mit `vorzeichen` wird das oberste Bit
/// als Vorzeichen gelesen.
///
/// # Safety
/// An der Adresse müssen so viele Bytes lesbar sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_lies(adresse_zoi: i64, bytes: i64, vorzeichen: bool) -> i64 {
    let p = adresse(adresse_zoi, "lies");
    unsafe {
        match (bytes, vorzeichen) {
            (1, true) => p.cast::<i8>().read_unaligned() as i64,
            (1, false) => p.read_unaligned() as i64,
            (2, true) => p.cast::<i16>().read_unaligned() as i64,
            (2, false) => p.cast::<u16>().read_unaligned() as i64,
            (4, true) => p.cast::<i32>().read_unaligned() as i64,
            (4, false) => p.cast::<u32>().read_unaligned() as i64,
            _ => p.cast::<i64>().read_unaligned(),
        }
    }
}

/// Eine ganze Zahl schreiben, in 1, 2, 4 oder 8 Bytes (was nicht hineinpasst, fällt oben weg).
///
/// # Safety
/// An der Adresse müssen so viele Bytes beschreibbar sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_schreib(adresse_zoi: i64, bytes: i64, wert: i64) {
    let p = adresse(adresse_zoi, "schreib");
    unsafe {
        match bytes {
            1 => p.write_unaligned(wert as u8),
            2 => p.cast::<u16>().write_unaligned(wert as u16),
            4 => p.cast::<u32>().write_unaligned(wert as u32),
            _ => p.cast::<i64>().write_unaligned(wert),
        }
    }
}

/// Eine Kommazahl lesen: 8 Bytes (`double`) oder 4 (`float`).
///
/// # Safety
/// An der Adresse müssen so viele Bytes lesbar sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_lies_komma(adresse_zoi: i64, bytes: i64) -> f64 {
    let p = adresse(adresse_zoi, "lies");
    unsafe { if bytes == 4 { p.cast::<f32>().read_unaligned() as f64 } else { p.cast::<f64>().read_unaligned() } }
}

/// # Safety
/// An der Adresse müssen so viele Bytes beschreibbar sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_schreib_komma(adresse_zoi: i64, bytes: i64, wert: f64) {
    let p = adresse(adresse_zoi, "schreib");
    unsafe {
        if bytes == 4 {
            p.cast::<f32>().write_unaligned(wert as f32);
        } else {
            p.cast::<f64>().write_unaligned(wert);
        }
    }
}

/// Der Text, der an der Adresse steht (bis zur ersten 0). An der Adresse 0 steht der leere Text.
///
/// # Safety
/// `adresse_zoi` muss 0 sein oder auf Bytes zeigen, die mit einer 0 enden.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_text(adresse_zoi: i64) -> *mut TextKopf {
    unsafe { oida_c_text_lesen_leer(adresse_zoi as usize as *const c_char) }
}

/// Genau so viele Bytes ab der Adresse als Text (auch wenn eine 0 darin vorkommt).
///
/// # Safety
/// An der Adresse müssen so viele Bytes lesbar sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_text_bytes(adresse_zoi: i64, laenge: i64) -> *mut TextKopf {
    if laenge <= 0 {
        return neuer_text(b"");
    }
    let p = adresse(adresse_zoi, "lies_text_bytes");
    let inhalt = unsafe { std::slice::from_raw_parts(p, laenge as usize) };
    neuer_text(String::from_utf8_lossy(inhalt).as_bytes())
}

/// Der Text als neuer Speicher für C (mit einer 0 am Ende); die Adresse davon.
///
/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_sp_text_neu(text: *const TextKopf) -> i64 {
    c_kopie(unsafe { bytes(text) }) as usize as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_hin_und_zurueck() {
        let _allein = crate::test_allein();
        let text = neuer_text("Grüß di\0weg".as_bytes());
        unsafe {
            let c = oida_c_text(text);
            assert_eq!(CStr::from_ptr(c).to_str().unwrap(), "Grüß di");
            let zurueck = oida_c_text_lesen(c);
            assert_eq!(bytes(zurueck), "Grüß di".as_bytes());
            oida_c_frei(c);
            assert!(oida_c_text_lesen(std::ptr::null()).is_null());
            assert_eq!(bytes(oida_c_text_lesen_leer(std::ptr::null())), b"");
        }
    }

    #[test]
    fn speicher_lesen_und_schreiben() {
        unsafe {
            let a = oida_sp_hol(16);
            assert_eq!(oida_sp_lies(a, 8, true), 0);
            oida_sp_schreib(a, 4, -2);
            assert_eq!((oida_sp_lies(a, 4, true), oida_sp_lies(a, 4, false)), (-2, 4_294_967_294));
            assert_eq!((oida_sp_lies(a, 1, true), oida_sp_lies(a, 1, false), oida_sp_lies(a, 2, false)), (-2, 254, 65_534));
            oida_sp_schreib(a + 8, 8, i64::MIN);
            assert_eq!(oida_sp_lies(a + 8, 8, true), i64::MIN);
            oida_sp_schreib_komma(a, 8, 1.5);
            assert_eq!(oida_sp_lies_komma(a, 8), 1.5);
            oida_sp_schreib_komma(a, 4, 0.25);
            assert_eq!(oida_sp_lies_komma(a, 4), 0.25);
            oida_sp_frei(a);

            let t = oida_sp_text_neu(neuer_text(b"Servas"));
            assert_eq!(bytes(oida_sp_text(t)), b"Servas");
            assert_eq!(bytes(oida_sp_text_bytes(t, 3)), b"Ser");
            assert_eq!(bytes(oida_sp_text(0)), b"");
            oida_sp_frei(t);
        }
    }
}
