//! Die Art eines Fehlers: `FEHLA("Datei gibt's ned", DateiFehla.NED_DO)`.
//!
//! Ein Fehler ist in OIDA ein Text (seine Meldung). Das bleibt so: Alles, was mit Fehlern
//! umgeht, weitergibt oder ausgibt, kennt nur diesen Text. (Was ein Thread zurückgibt, wandert
//! als Ganzes zum Wartenden: Der Text bleibt derselbe, also auch seine Art. In einen Thread
//! hinein kann ein Fehler nicht.) Die Art
//! (ein Wert einer `AUFZÖHLUNG`) steht daneben, in einer Tabelle: Zu welchem Text gehört welche
//! Aufzählung und welcher Wert. Eingetragen wird, wenn ein Fehler mit Art entsteht; ausgetragen,
//! wenn sein Text freigegeben wird. Ein Programm, das keine Arten verwendet, merkt davon nichts:
//! Beim Freigeben wird nur eine Zahl angeschaut.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};

use super::{TextKopf, bytes, neuer_text};

/// Wie viele Fehler gerade eine Art haben. Solange es keiner ist, braucht niemand die Tabelle.
static ANZAHL: AtomicUsize = AtomicUsize::new(0);

/// Adresse des Textes -> (Name der Aufzählung, Nummer des Werts).
static ARTEN: LazyLock<Mutex<HashMap<usize, (Vec<u8>, i64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn tabelle() -> MutexGuard<'static, HashMap<usize, (Vec<u8>, i64)>> {
    ARTEN.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner())
}

fn trag_ein(text: *const TextKopf, art: (Vec<u8>, i64)) {
    if tabelle().insert(text as usize, art).is_none() {
        ANZAHL.fetch_add(1, Ordering::SeqCst);
    }
}

/// Wird ein Text freigegeben, verschwindet auch seine Art (sonst hätte ein neuer Text, der
/// zufällig an derselben Stelle landet, plötzlich eine).
pub(crate) fn vergiss(text: *const TextKopf) {
    if ANZAHL.load(Ordering::Relaxed) == 0 {
        return;
    }
    if tabelle().remove(&(text as usize)).is_some() {
        ANZAHL.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Der zweite Text bekommt die Art des ersten (wenn der eine hat).
fn uebertrag(von: *const TextKopf, nach: *const TextKopf) {
    if ANZAHL.load(Ordering::Relaxed) == 0 || von == nach {
        return;
    }
    let art = tabelle().get(&(von as usize)).cloned();
    if let Some(art) = art {
        trag_ein(nach, art);
    }
}

/// `FEHLA(meldung, Aufzählung.WERT)`: ein neuer Fehler mit dieser Meldung und dieser Art.
///
/// # Safety
/// `meldung` und `typ` müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_fehler_mit_art(meldung: *const TextKopf, typ: *const TextKopf, wert: i64) -> *mut TextKopf {
    // Immer ein eigener Text: Die Meldung kann ein fester Text aus dem Programm sein, den es
    // nur einmal gibt, und zwei Fehler mit derselben Meldung können verschiedene Arten haben.
    let neu = neuer_text(unsafe { bytes(meldung) });
    trag_ein(neu, (unsafe { bytes(typ) }.to_vec(), wert));
    neu
}

/// `FEHLA(meldung, aundara_fehla)`: ein neuer Fehler mit dieser Meldung und der Art des anderen
/// (so lässt sich eine Meldung ergänzen, ohne dass die Art verloren geht).
///
/// # Safety
/// Beide müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_fehler_wie(meldung: *const TextKopf, vorlage: *const TextKopf) -> *mut TextKopf {
    let neu = neuer_text(unsafe { bytes(meldung) });
    uebertrag(vorlage, neu);
    neu
}

/// Die Nummer des Werts, wenn der Fehler eine Art aus dieser Aufzählung hat; sonst -1.
///
/// # Safety
/// `fehler` und `typ` müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_fehler_art(fehler: *const TextKopf, typ: *const TextKopf) -> i64 {
    if ANZAHL.load(Ordering::Relaxed) == 0 {
        return -1;
    }
    match tabelle().get(&(fehler as usize)) {
        Some((name, wert)) if name.as_slice() == unsafe { bytes(typ) } => *wert,
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oida_text_frei;

    #[test]
    fn art_kommt_und_geht_mit_dem_text() {
        unsafe {
            let (datei, netz) = (neuer_text(b"DateiFehla"), neuer_text(b"NetzFehla"));
            let meldung = neuer_text(b"gibt's ned");
            let fehler = oida_fehler_mit_art(meldung, datei, 2);
            assert_ne!(fehler as *const TextKopf, meldung as *const TextKopf);
            assert_eq!(bytes(fehler), b"gibt's ned");
            assert_eq!(oida_fehler_art(fehler, datei), 2);
            // Eine andere Aufzählung: keine Art von dort. Ein gewöhnlicher Fehler hat gar keine.
            assert_eq!(oida_fehler_art(fehler, netz), -1);
            assert_eq!(oida_fehler_art(meldung, datei), -1);
            // Mit neuer Meldung, aber derselben Art; von einem ohne Art kommt keine.
            let mehr = oida_fehler_wie(netz, fehler);
            assert_eq!((bytes(mehr), oida_fehler_art(mehr, datei)), (&b"NetzFehla"[..], 2));
            let ohne = oida_fehler_wie(netz, meldung);
            assert_eq!(oida_fehler_art(ohne, datei), -1);
            // Von Hand übertragen.
            let kopie = neuer_text(bytes(fehler));
            uebertrag(fehler, kopie);
            assert_eq!(oida_fehler_art(kopie, datei), 2);
            // Mit dem Text verschwindet der Eintrag.
            for text in [fehler, mehr, kopie] {
                assert!(tabelle().contains_key(&(text as usize)));
                (*text).zaehler = 0;
                oida_text_frei(text);
                assert!(!tabelle().contains_key(&(text as usize)));
            }
            for text in [ohne, meldung, datei, netz] {
                (*text).zaehler = 0;
                oida_text_frei(text);
            }
        }
    }
}
