//! Der Testlauf (für `oida test`).
//!
//! Mit `oida test` übersetzt der Compiler ein Programm so, dass statt seines Hauptprogramms
//! seine Tests laufen (`TESTFOI "..." ... PASST SCHO`). Jeder Test ist eine Funktion, die einen
//! Fehler zurückgibt, wenn er gescheitert ist. Hier wird mitgeschrieben und gemeldet:
//!
//! ```text
//!   passt   Summe von drei Zoin
//!   FOISCH  Durchschnitt (Zeile 12)
//!           erwoat: schnitt([2, 4]) == 3.0
//!           woa:    2.0 == 3.0
//! ```
//!
//! Was eine Erwartung (`ERWOAT`) zu melden hat, schreibt der Test selbst, bevor er aufhört;
//! er gibt dann [`GEMELDET`] zurück. Jeder andere Fehler wird hier als `FEHLA` gemeldet.
//!
//! Bricht ein Test das ganze Programm ab (eine Stelle, die es in der Liste nicht gibt), soll
//! der Compiler mit dem nächsten weitermachen können. Dafür steht in einer Datei
//! (`OIDA_TEST_STAND`), welcher Test begonnen hat und wie er ausgegangen ist, und mit
//! `OIDA_TEST_AB` fängt ein neuer Lauf erst bei einem späteren Test an.

use std::fs::File;
use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

use super::{TextKopf, ZEILENWEISE, bytes, leeren, schreib, text_loslassen};

/// Das gibt ein Test zurück, dessen Erwartung nicht gestimmt hat (so steht es auch im
/// Compiler, `typen::TEST_GEMELDET`): Die Meldung dazu hat er schon geschrieben.
const GEMELDET: &str = "\u{1}oida: scho gmödt";

/// Die Datei, in der der Stand mitgeschrieben wird (wenn `oida test` das Programm gestartet hat).
static STAND: Mutex<Option<File>> = Mutex::new(None);
static GEPASST: AtomicI64 = AtomicI64::new(0);
static GESCHEITERT: AtomicI64 = AtomicI64::new(0);

fn merke(zeile: &str) {
    let mut stand = STAND.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner());
    if let Some(datei) = stand.as_mut() {
        let _ = writeln!(datei, "{zeile}");
        let _ = datei.flush();
    }
}

/// # Safety
/// `name` muss ein gültiger Text sein.
unsafe fn in_einer_zeile(name: *const TextKopf) -> String {
    String::from_utf8_lossy(unsafe { bytes(name) }).replace(['\n', '\r'], " ")
}

/// Am Anfang des Testlaufs. Gibt zurück, bei welchem Test es losgeht (davor: überspringen).
#[unsafe(no_mangle)]
pub extern "C" fn oida_test_anfang(anzahl: i64) -> i64 {
    let stand = std::env::var_os("OIDA_TEST_STAND").filter(|p| !p.is_empty()).map(std::path::PathBuf::from);
    anfang(anzahl, stand.as_deref());
    std::env::var("OIDA_TEST_AB").ok().and_then(|ab| ab.trim().parse::<i64>().ok()).unwrap_or(0)
}

fn anfang(anzahl: i64, stand: Option<&std::path::Path>) {
    // Jede Zeile kommt gleich hinaus: Stürzt ein Test ab, soll davor nichts verloren gehen.
    ZEILENWEISE.store(true, Ordering::SeqCst);
    if let Some(pfad) = stand {
        let datei = std::fs::OpenOptions::new().create(true).append(true).open(pfad).ok();
        *STAND.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner()) = datei;
    }
    merke(&format!("n {anzahl}"));
}

/// Ein Test fängt an.
///
/// # Safety
/// `name` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_test_beginn(nummer: i64, name: *const TextKopf) {
    merke(&format!("b {nummer} {}", unsafe { in_einer_zeile(name) }));
}

/// Ein Test ist fertig. `fehler` ist null, wenn er gepasst hat, sonst der Fehler, den er
/// zurückgegeben hat (er gehört ab hier der Laufzeit).
///
/// # Safety
/// `name` muss ein gültiger Text sein, `fehler` null oder ein gültiger Text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_test_ende(nummer: i64, name: *const TextKopf, fehler: *mut TextKopf) {
    let name = unsafe { in_einer_zeile(name) };
    if fehler.is_null() {
        schreib(format!("  passt   {name}\n").as_bytes());
        GEPASST.fetch_add(1, Ordering::SeqCst);
        merke(&format!("e {nummer} 1"));
    } else {
        let meldung = String::from_utf8_lossy(unsafe { bytes(fehler) }).into_owned();
        if meldung != GEMELDET {
            // Kein ERWOAT, sondern ein Fehler, der aus dem Test herausgekommen ist (PROBIER, GIB ZRUCK FEHLA).
            let eingerueckt = meldung.replace('\n', "\n                 ");
            schreib(format!("  FOISCH  {name}\n          FEHLA: {eingerueckt}\n").as_bytes());
        }
        GESCHEITERT.fetch_add(1, Ordering::SeqCst);
        merke(&format!("e {nummer} 0"));
        unsafe { text_loslassen(fehler) };
    }
    leeren();
}

/// Am Ende des Testlaufs. Gibt zurück, womit das Programm aufhört: 0, wenn alles gepasst hat.
#[unsafe(no_mangle)]
pub extern "C" fn oida_test_schluss() -> i32 {
    let (gepasst, gescheitert) = (GEPASST.load(Ordering::SeqCst), GESCHEITERT.load(Ordering::SeqCst));
    let allein = STAND.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner()).is_none();
    if allein {
        // Ohne `oida test` darüber zählt das Programm selbst zusammen.
        schreib(format!("{gepasst} von {} Tests passn.\n", gepasst + gescheitert).as_bytes());
    }
    leeren();
    i32::from(gescheitert > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::neuer_text;

    #[test]
    fn ein_lauf_schreibt_mit_was_passiert() {
        let _allein = crate::test_allein();
        let ordner = std::env::temp_dir().join(format!("oida-testlauf-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let stand = ordner.join("stand.txt");
        let _ = std::fs::remove_file(&stand);
        anfang(3, Some(&stand));
        unsafe {
            let name = neuer_text("zwa\nZeilen".as_bytes());
            oida_test_beginn(1, name);
            oida_test_ende(1, name, std::ptr::null_mut());
            oida_test_beginn(2, name);
            // Der Fehler gehört danach der Laufzeit: Sie gibt ihn frei.
            let fehler = neuer_text(GEMELDET.as_bytes());
            oida_test_ende(2, name, fehler);
            oida_test_beginn(3, name);
        }
        assert_eq!(oida_test_schluss(), 1);
        *STAND.lock().unwrap() = None;
        ZEILENWEISE.store(false, Ordering::SeqCst);
        let inhalt = std::fs::read_to_string(&stand).unwrap();
        assert_eq!(inhalt, "n 3\nb 1 zwa Zeilen\ne 1 1\nb 2 zwa Zeilen\ne 2 0\nb 3 zwa Zeilen\n");
        let _ = std::fs::remove_dir_all(&ordner);
    }
}
