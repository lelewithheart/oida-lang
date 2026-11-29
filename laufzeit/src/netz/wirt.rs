//! Was der HTTP-Server (`BRAUCH wirt OIDA`) von der Laufzeit braucht.
//!
//! Der Server selbst ist in OIDA geschrieben (`bibliothek/wirt.oida`): Wege, Behandler, Threads.
//! Hier steht nur, was Bytes zählt: eine Zeile mit Höchstlänge lesen, genau so viele Bytes lesen,
//! wie der Kopf ansagt, die Antwort samt ihrer Länge hinschicken, die Verbindung so zumachen, dass
//! die Antwort sicher ankommt, und die Schreibweise mit `%` in Adressen.

use std::io::{BufRead, Read, Write};
use std::net::Shutdown;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::{VERBINDUNGEN, mit_verbindung, text_von, wartezeit};
use crate::dateien::merke_fehler;
use crate::{ListenKopf, TextKopf, bytes, neuer_text};

/// Der Wirt hört auf: Wer noch auf eine Anfrage wartet, soll es lassen.
static SCHLUSS: AtomicBool = AtomicBool::new(false);

/// So lange wartet ein Leser am Stück, bevor er nachsieht, ob der Wirt noch bedient.
const STUECK: Duration = Duration::from_millis(200);

/// `bedien()` fängt an (`false`) oder hört auf (`true`). Beim Aufhören geben alle auf, die gerade
/// auf den Rest einer Anfrage warten: Sonst hielte ein Gast, der sich verbindet und schweigt, den
/// Schluss so lange auf, wie die Wartezeit dauert.
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_wirt_schluss(jo: bool) {
    SCHLUSS.store(jo, Ordering::SeqCst);
}

/// Beim Lesen ist die Zeit für ein Stück um. Weiter warten, wenn der Wirt noch bedient und die
/// ganze Wartezeit (`bis`) noch nicht vorbei ist.
fn weiter_warten(fehler: &std::io::Error, bis: Option<Instant>) -> bool {
    use std::io::ErrorKind::*;
    matches!(fehler.kind(), WouldBlock | TimedOut | Interrupted)
        && !SCHLUSS.load(Ordering::SeqCst)
        && bis.is_none_or(|bis| Instant::now() < bis)
}

/// Die nächste Zeile ohne ihr Ende, wenn sie höchstens `hoechstens` Bytes hat. Ist sie länger,
/// kommt ein Text zurück, der nur aus einem Zeilenende besteht (das kann eine Zeile nie sein).
/// Null heißt: Die andere Seite hat zugemacht, oder es kommt nichts mehr.
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_zeile_bis(nummer: i64, hoechstens: i64) -> *mut TextKopf {
    let grenze = hoechstens.clamp(1, 1 << 24) as usize;
    let zeile = mit_verbindung(nummer, |v| {
        let bis = wartezeit().map(|zeit| Instant::now() + zeit);
        // (Die Wartezeit gehört unter Windows zum einzelnen Griff: Sie muss an dem stehen, der liest.)
        let _ = v.lesen.get_ref().set_read_timeout(Some(STUECK));
        let mut zeile = Vec::new();
        // Zwei Bytes mehr: für das Zeilenende.
        let mut begrenzt = (&mut v.lesen).take(grenze as u64 + 2);
        loop {
            // Was vor einer Pause schon gelesen war, steht in `zeile` und bleibt dort.
            match begrenzt.read_until(b'\n', &mut zeile) {
                Ok(_) => return Ok(zeile),
                Err(fehler) if weiter_warten(&fehler, bis) => {}
                Err(fehler) => return Err(fehler),
            }
        }
    });
    let Some(mut zeile) = zeile.filter(|z| !z.is_empty()) else { return std::ptr::null_mut() };
    if zeile.last() == Some(&b'\n') {
        zeile.pop();
        if zeile.last() == Some(&b'\r') {
            zeile.pop();
        }
    }
    if zeile.len() > grenze {
        return neuer_text(b"\n");
    }
    neuer_text(String::from_utf8_lossy(&zeile).as_bytes())
}

/// Genau `anzahl` Bytes, als Text. Null, wenn vorher Schluss ist.
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_text_genau(nummer: i64, anzahl: i64) -> *mut TextKopf {
    let anzahl = anzahl.clamp(0, 1 << 30) as usize;
    let gelesen = mit_verbindung(nummer, |v| {
        let bis = wartezeit().map(|zeit| Instant::now() + zeit);
        let _ = v.lesen.get_ref().set_read_timeout(Some(STUECK));
        let mut puffer = vec![0u8; anzahl];
        let mut da = 0;
        while da < anzahl {
            match v.lesen.read(&mut puffer[da..]) {
                Ok(0) => return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof)),
                Ok(dazu) => da += dazu,
                Err(fehler) if weiter_warten(&fehler, bis) => {}
                Err(fehler) => return Err(fehler),
            }
        }
        Ok(puffer)
    });
    match gelesen {
        Some(puffer) => neuer_text(String::from_utf8_lossy(&puffer).as_bytes()),
        None => std::ptr::null_mut(),
    }
}

/// Was hinter dem Code in der ersten Zeile der Antwort steht.
fn grund(code: i64) -> &'static str {
    match code {
        100 => "Continue",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        413 => "Content Too Large",
        414 => "URI Too Long",
        415 => "Unsupported Media Type",
        418 => "I'm a teapot",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        _ => "OIDA",
    }
}

/// Der Anfang einer Antwort: die Zeile mit dem Code, die Köpfe, die Länge des Inhalts. Die
/// Verbindung wird nach jeder Antwort zugemacht; das steht auch drin. Ein Zeilenende in einem
/// Kopf würde der anderen Seite einen zweiten Kopf unterschieben: Es wird zu einem Leerzeichen.
fn kopf_bauen(code: i64, koepfe: &[String], laenge: u64) -> Vec<u8> {
    let code = if (100..=999).contains(&code) { code } else { 500 };
    let mut kopf = format!("HTTP/1.1 {code} {}\r\n", grund(code));
    for zeile in koepfe {
        let sauber: String = zeile.chars().map(|z| if z == '\r' || z == '\n' { ' ' } else { z }).collect();
        // Die Länge und das Zumachen bestimmt der Wirt selbst.
        let name = sauber.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        if name.is_empty() || name == "content-length" || name == "connection" || name == "transfer-encoding" {
            continue;
        }
        kopf.push_str(&sauber);
        kopf.push_str("\r\n");
    }
    kopf.push_str(&format!("Content-Length: {laenge}\r\nConnection: close\r\n\r\n"));
    kopf.into_bytes()
}

/// # Safety
/// `koepfe` muss eine gültige Liste von Texten sein.
unsafe fn texte_von(koepfe: *const ListenKopf) -> Vec<String> {
    unsafe {
        let l = &*koepfe;
        std::slice::from_raw_parts(l.daten as *const *const TextKopf, l.laenge as usize).iter().map(|t| text_von(*t)).collect()
    }
}

/// Schickt eine HTTP-Antwort: Code, Köpfe (jeder als "Nom: Wert"), Inhalt. Mit `nur_kopf`
/// (die Antwort auf HEAD) bleibt der Inhalt weg; seine Länge steht trotzdem da.
///
/// # Safety
/// `koepfe` muss eine gültige Liste von Texten sein, `inhalt` ein gültiger Text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_netz_http_antwort(
    nummer: i64,
    code: i64,
    koepfe: *const ListenKopf,
    inhalt: *const TextKopf,
    nur_kopf: bool,
) -> bool {
    let (koepfe, inhalt) = unsafe { (texte_von(koepfe), bytes(inhalt)) };
    let mut alles = kopf_bauen(code, &koepfe, inhalt.len() as u64);
    if !nur_kopf {
        alles.extend_from_slice(inhalt);
    }
    mit_verbindung(nummer, |v| v.schreiben.write_all(&alles).and_then(|()| v.schreiben.flush())).is_some()
}

/// Wie [`oida_netz_http_antwort`], aber der Inhalt ist eine Datei, Byte für Byte. `false` heißt:
/// Die Datei lässt sich nicht aufmachen, und es ist noch nichts geschickt.
///
/// # Safety
/// `koepfe` muss eine gültige Liste von Texten sein, `pfad` ein gültiger Text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_netz_http_datei(
    nummer: i64,
    code: i64,
    koepfe: *const ListenKopf,
    pfad: *const TextKopf,
    nur_kopf: bool,
) -> bool {
    let (koepfe, pfad) = unsafe { (texte_von(koepfe), text_von(pfad)) };
    let offen = std::fs::File::open(&pfad).and_then(|datei| {
        let angaben = datei.metadata()?;
        if angaben.is_dir() {
            return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        }
        Ok((datei, angaben.len()))
    });
    let (mut datei, laenge) = match offen {
        Ok(offen) => offen,
        Err(fehler) => {
            merke_fehler(&fehler);
            return false;
        }
    };
    let kopf = kopf_bauen(code, &koepfe, laenge);
    // Ab hier ist etwas unterwegs: Reißt die Verbindung, ist das nicht mehr zu ändern.
    let _ = mit_verbindung(nummer, |v| {
        v.schreiben.write_all(&kopf)?;
        if !nur_kopf {
            std::io::copy(&mut datei, &mut v.schreiben)?;
        }
        v.schreiben.flush()
    });
    true
}

/// Macht die Verbindung nach einer Antwort zu: erst die eigene Richtung, dann kurz warten, bis
/// die andere Seite fertig ist. (Wer sofort alles zumacht, während noch Ungelesenes da ist, reißt
/// der anderen Seite die Antwort unter den Händen weg.)
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_http_zu(nummer: i64) {
    if let Some(mut verbindung) = VERBINDUNGEN.nimm(nummer) {
        let _ = verbindung.schreiben.shutdown(Shutdown::Write);
        // (Die Wartezeit gehört unter Windows zum einzelnen Griff: Sie muss an dem stehen, der liest.)
        let _ = verbindung.lesen.get_ref().set_read_timeout(Some(Duration::from_millis(500)));
        let mut rest = [0u8; 4096];
        let mut gelesen = 0usize;
        while gelesen < (1 << 20) {
            match verbindung.lesen.read(&mut rest) {
                Ok(anzahl) if anzahl > 0 => gelesen += anzahl,
                _ => break,
            }
        }
        let _ = verbindung.schreiben.shutdown(Shutdown::Both);
    }
}

fn sechzehner(zeichen: Option<&u8>) -> Option<u8> {
    (*zeichen? as char).to_digit(16).map(|z| z as u8)
}

/// Macht aus `%C3%B6` wieder die Bytes, die gemeint sind. Mit `plus` wird `+` zum Leerzeichen
/// (so stehen Formulare und das hinter dem Fragezeichen da). Ein `%` ohne zwei Ziffern bleibt stehen.
fn auspacken(roh: &[u8], plus: bool) -> Vec<u8> {
    let mut aus = Vec::with_capacity(roh.len());
    let mut i = 0;
    while i < roh.len() {
        match roh[i] {
            b'%' => match (sechzehner(roh.get(i + 1)), sechzehner(roh.get(i + 2))) {
                (Some(hoch), Some(tief)) => {
                    aus.push(hoch * 16 + tief);
                    i += 2;
                }
                _ => aus.push(b'%'),
            },
            b'+' if plus => aus.push(b' '),
            anderes => aus.push(anderes),
        }
        i += 1;
    }
    aus
}

/// Alles außer Buchstaben, Ziffern und `- _ . ~` wird zu `%XX`.
fn einpacken(roh: &[u8]) -> String {
    let mut aus = String::with_capacity(roh.len());
    for &byte in roh {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            aus.push(byte as char);
        } else {
            aus.push_str(&format!("%{byte:02X}"));
        }
    }
    aus
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_netz_url_auspacken(text: *const TextKopf, plus: bool) -> *mut TextKopf {
    let aus = auspacken(unsafe { bytes(text) }, plus);
    neuer_text(String::from_utf8_lossy(&aus).as_bytes())
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_netz_url_einpacken(text: *const TextKopf) -> *mut TextKopf {
    neuer_text(einpacken(unsafe { bytes(text) }).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen_ein_und_auspacken() {
        assert_eq!(einpacken("Grüß di!".as_bytes()), "Gr%C3%BC%C3%9F%20di%21");
        assert_eq!(einpacken(b"a-b_c.d~e/f"), "a-b_c.d~e%2Ff");
        assert_eq!(auspacken(b"Gr%C3%BC%c3%9f+di%21", true), "Grüß di!".as_bytes());
        assert_eq!(auspacken(b"a+b", false), b"a+b");
        // Ein % ohne zwei Ziffern bleibt, wie es ist.
        assert_eq!(auspacken(b"100%", true), b"100%");
        assert_eq!(auspacken(b"%zz%4", true), b"%zz%4");
        assert_eq!(auspacken(b"%2e%2E%2f", false), b"../");
    }

    #[test]
    fn kopf_einer_antwort() {
        let kopf = kopf_bauen(200, &["content-type: text/plain".to_string()], 7);
        assert_eq!(
            String::from_utf8(kopf).unwrap(),
            "HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\nContent-Length: 7\r\nConnection: close\r\n\r\n"
        );
        // Ein Zeilenende in einem Kopf schiebt keinen zweiten Kopf unter, und die Länge bestimmt der Wirt.
        let kopf = kopf_bauen(404, &["x-a: 1\r\nset-cookie: bös".to_string(), "Content-Length: 99".to_string(), ": leer".to_string()], 0);
        assert_eq!(
            String::from_utf8(kopf).unwrap(),
            "HTTP/1.1 404 Not Found\r\nx-a: 1  set-cookie: bös\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        assert!(String::from_utf8(kopf_bauen(7, &[], 0)).unwrap().starts_with("HTTP/1.1 500 Internal Server Error\r\n"));
        assert!(String::from_utf8(kopf_bauen(299, &[], 0)).unwrap().starts_with("HTTP/1.1 299 OIDA\r\n"));
    }
}
