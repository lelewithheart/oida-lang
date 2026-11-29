//! Verweise, die nicht mitzählen: ein Feld mit `SCHWOCH` davor.
//!
//! Gewöhnlich hält jedes Feld sein Objekt fest (es zählt mit). Zeigen zwei Objekte aufeinander,
//! halten sie sich gegenseitig fest und werden nie freigegeben. Ein Feld mit `SCHWOCH` zählt
//! nicht mit: Es zeigt auf das Objekt, solange es das gibt, und ist `NIX`, sobald es weg ist.
//!
//! Dafür zeigt so ein Feld nicht direkt auf das Objekt, sondern auf einen **Anker**: eine kleine
//! Zelle am Heap mit einem Zähler und dem Zeiger auf das Objekt. Zu jedem Objekt gibt es
//! höchstens einen Anker (welcher, steht in einer Tabelle); alle Felder, die schwach auf das
//! Objekt zeigen, teilen ihn sich und zählen bei ihm mit. Wird das Objekt freigegeben, wird im
//! Anker der Zeiger gelöscht: Wer danach liest, bekommt `NIX`. Der Anker selbst verschwindet,
//! wenn kein Feld mehr auf ihn zeigt.
//!
//! Objekte gehören immer einem Thread (zu einem anderen können sie nicht), darum hat jeder
//! Thread seine eigene Tabelle. Ein Programm ohne `SCHWOCH` merkt von alldem nichts: Beim
//! Freigeben eines Objekts wird nur eine Zahl angeschaut.

use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{abbruch_compiler, gezaehlt};

#[repr(C)]
pub struct Anker {
    /// Wie viele Felder auf diesen Anker zeigen.
    zaehler: i64,
    /// Das Objekt, oder null, wenn es das nicht mehr gibt.
    ziel: *mut u8,
}

/// Wie viele Anker es im ganzen Programm gerade gibt. Solange es keiner ist, braucht beim
/// Freigeben eines Objekts niemand in eine Tabelle zu schauen.
static ANKER_DA: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Adresse des Objekts -> sein Anker.
    static ANKER: RefCell<HashMap<usize, *mut Anker>> = RefCell::new(HashMap::new());
}

fn anker_fuer(objekt: *mut u8) -> *mut Anker {
    ANKER.with(|alle| {
        let mut alle = alle.borrow_mut();
        if let Some(anker) = alle.get(&(objekt as usize)) {
            return *anker;
        }
        let layout = Layout::new::<Anker>();
        let anker = unsafe { alloc(layout) } as *mut Anker;
        if anker.is_null() {
            handle_alloc_error(layout);
        }
        unsafe { anker.write(Anker { zaehler: 0, ziel: objekt }) };
        gezaehlt(1);
        ANKER_DA.fetch_add(1, Ordering::SeqCst);
        alle.insert(objekt as usize, anker);
        anker
    })
}

/// Ein Feld lässt seinen Anker los. Zeigt keines mehr auf ihn, verschwindet er.
unsafe fn lass(anker: *mut Anker) {
    if anker.is_null() {
        return;
    }
    unsafe {
        (*anker).zaehler -= 1;
        if (*anker).zaehler > 0 {
            return;
        }
        if (*anker).zaehler < 0 {
            abbruch_compiler("a Anker wird öfta losglossn ois ghoitn");
        }
        // Gibt es das Objekt noch, kennt die Tabelle den Anker: dort austragen.
        let ziel = (*anker).ziel;
        if !ziel.is_null() {
            ANKER.with(|alle| alle.borrow_mut().remove(&(ziel as usize)));
        }
        dealloc(anker as *mut u8, Layout::new::<Anker>());
        gezaehlt(-1);
        ANKER_DA.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Ein Objekt wird freigegeben: Sein Anker (wenn es einen hat) zeigt ab jetzt auf nichts.
pub(crate) fn objekt_weg(objekt: *mut u8) {
    if ANKER_DA.load(Ordering::Relaxed) == 0 {
        return;
    }
    let anker = ANKER.with(|alle| alle.borrow_mut().remove(&(objekt as usize)));
    if let Some(anker) = anker {
        unsafe { (*anker).ziel = std::ptr::null_mut() };
    }
}

/// `objekt.feld = wert` bei einem Feld mit SCHWOCH: Das Feld zeigt ab jetzt (ohne mitzuzählen)
/// auf dieses Objekt, oder auf nichts, wenn `objekt` null ist.
///
/// # Safety
/// `feld` muss auf den Platz des Feldes zeigen (dort steht ein Anker oder null), `objekt` muss
/// null oder ein lebendes Objekt sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_schwach_setzen(feld: *mut *mut Anker, objekt: *mut u8) {
    unsafe {
        let alt = *feld;
        let neu = if objekt.is_null() {
            std::ptr::null_mut()
        } else {
            let anker = anker_fuer(objekt);
            (*anker).zaehler += 1;
            anker
        };
        *feld = neu;
        // Erst danach loslassen: Es kann derselbe Anker sein (a.eltern = a.eltern).
        lass(alt);
    }
}

/// Liest ein Feld mit SCHWOCH: das Objekt (für den Aufrufer mitgezählt), oder null, wenn das
/// Feld leer ist oder es das Objekt nicht mehr gibt.
///
/// # Safety
/// `anker` muss null oder ein Anker sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_schwach_lesen(anker: *mut Anker) -> *mut u8 {
    unsafe {
        if anker.is_null() || (*anker).ziel.is_null() {
            return std::ptr::null_mut();
        }
        // Vorne im Objekt steht sein Zähler.
        let ziel = (*anker).ziel;
        *(ziel as *mut i64) += 1;
        ziel
    }
}

/// Das Objekt, zu dem das Feld gehört, wird freigegeben: Das Feld lässt seinen Anker los.
///
/// # Safety
/// `anker` muss null oder ein Anker sein, den dieses Feld hält.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_schwach_lass(anker: *mut Anker) {
    unsafe { lass(anker) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein "Objekt" für den Test: nur der Kopf (Zähler und Zeiger auf die Klasse).
    fn objekt() -> *mut u8 {
        Box::into_raw(Box::new([1i64, 0i64])) as *mut u8
    }

    unsafe fn weg(objekt: *mut u8) {
        objekt_weg(objekt);
        drop(unsafe { Box::from_raw(objekt as *mut [i64; 2]) });
    }

    #[test]
    fn schwaches_feld_sieht_ob_es_das_objekt_noch_gibt() {
        unsafe {
            let (a, b) = (objekt(), objekt());
            let mut feld1: *mut Anker = std::ptr::null_mut();
            let mut feld2: *mut Anker = std::ptr::null_mut();
            assert!(oida_schwach_lesen(feld1).is_null());
            // Zwei Felder auf dasselbe Objekt teilen sich einen Anker.
            oida_schwach_setzen(&mut feld1, a);
            oida_schwach_setzen(&mut feld2, a);
            assert_eq!(feld1, feld2);
            assert_eq!((*feld1).zaehler, 2);
            // Lesen zählt beim Objekt mit (für den, der liest), das Feld selbst nicht.
            assert_eq!(*(a as *const i64), 1);
            assert_eq!(oida_schwach_lesen(feld1), a);
            assert_eq!(*(a as *const i64), 2);
            *(a as *mut i64) = 1;
            // Auf ein anderes Objekt umsetzen, dann wieder zurück; und auf sich selbst.
            oida_schwach_setzen(&mut feld2, b);
            assert_ne!(feld1, feld2);
            assert_eq!((*feld1).zaehler, 1);
            oida_schwach_setzen(&mut feld2, a);
            oida_schwach_setzen(&mut feld2, a);
            assert_eq!((feld1, (*feld1).zaehler), (feld2, 2));
            // Das Objekt verschwindet: Beide Felder lesen ab jetzt nichts mehr.
            weg(a);
            assert!(oida_schwach_lesen(feld1).is_null() && oida_schwach_lesen(feld2).is_null());
            // Ein Feld auf NIX setzen und das andere loslassen: Der Anker geht mit dem letzten.
            oida_schwach_setzen(&mut feld1, std::ptr::null_mut());
            assert!(feld1.is_null());
            oida_schwach_lass(feld2);
            // Ein Anker, dessen Objekt es noch gibt, trägt sich beim Verschwinden aus der Tabelle aus:
            // Das nächste Feld bekommt einen frischen.
            oida_schwach_setzen(&mut feld1, b);
            oida_schwach_lass(feld1);
            // (Das Feld gibt es danach nicht mehr; für den Test beginnt es wieder leer.)
            feld1 = std::ptr::null_mut();
            assert!(!ANKER.with(|alle| alle.borrow().contains_key(&(b as usize))));
            oida_schwach_setzen(&mut feld1, b);
            assert_eq!(oida_schwach_lesen(feld1), b);
            oida_schwach_lass(feld1);
            weg(b);
        }
    }
}
