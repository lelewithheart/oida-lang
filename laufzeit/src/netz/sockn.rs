//! WebSockets für den Wirt (`w.sockn(...)` in `bibliothek/wirt.oida`).
//!
//! Ein Gast kommt mit einer gewöhnlichen HTTP-Anfrage und bittet darum, die Verbindung als
//! WebSocket weiterzuführen. Sagt der Wirt ja ([`oida_netz_sockn_auf`]), wandert die Verbindung
//! aus der Tabelle der gewöhnlichen Verbindungen hierher. Ab dann reden beide Seiten in Rahmen
//! (RFC 6455), jede, wann sie will: Darum hat ein Sockn zwei Hälften, eine zum Lesen (dort wartet
//! ein Thread auf die nächste Nachricht) und eine zum Schreiben (von dort schickt der Wirt).

use std::collections::BTreeMap;
use std::io::{BufReader, Read, Write};
use std::net::Shutdown;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use super::{Strom, VERBINDUNGEN, text_von};
use crate::{TextKopf, bytes, neuer_text};

struct Sockn {
    lesen: Mutex<BufReader<Strom>>,
    schreiben: Mutex<Strom>,
    /// Zum Zumachen von außen, während ein anderer Thread beim Lesen wartet.
    griff: Strom,
    /// Der Abschied ist schon geschickt.
    verabschiedet: AtomicBool,
}

/// Die offenen Sockn, unter der Nummer, die ihre Verbindung als gewöhnliche hatte (die wird nie
/// ein zweites Mal vergeben).
static SOCKN: Mutex<BTreeMap<i64, Arc<Sockn>>> = Mutex::new(BTreeMap::new());

fn sperre<T>(schloss: &Mutex<T>) -> MutexGuard<'_, T> {
    schloss.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner())
}

fn sockn(nummer: i64) -> Option<Arc<Sockn>> {
    sperre(&SOCKN).get(&nummer).cloned()
}

// ------------------------------------------------------------ der Handschlag

/// SHA-1 (RFC 3174). Für nichts Geheimes: Der Handschlag von WebSockets verlangt genau das.
fn sha1(daten: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut alles = daten.to_vec();
    alles.push(0x80);
    while alles.len() % 64 != 56 {
        alles.push(0);
    }
    alles.extend_from_slice(&((daten.len() as u64) * 8).to_be_bytes());
    for block in alles.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, wort) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([wort[0], wort[1], wort[2], wort[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wort) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let neu = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wort);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = neu;
        }
        for (ziel, wert) in h.iter_mut().zip([a, b, c, d, e]) {
            *ziel = ziel.wrapping_add(wert);
        }
    }
    let mut aus = [0u8; 20];
    for (i, wort) in h.iter().enumerate() {
        aus[i * 4..i * 4 + 4].copy_from_slice(&wort.to_be_bytes());
    }
    aus
}

fn base64(daten: &[u8]) -> String {
    const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for drei in daten.chunks(3) {
        let zahl = (drei[0] as u32) << 16 | (*drei.get(1).unwrap_or(&0) as u32) << 8 | *drei.get(2).unwrap_or(&0) as u32;
        aus.push(ZEICHEN[(zahl >> 18) as usize & 63] as char);
        aus.push(ZEICHEN[(zahl >> 12) as usize & 63] as char);
        aus.push(if drei.len() > 1 { ZEICHEN[(zahl >> 6) as usize & 63] as char } else { '=' });
        aus.push(if drei.len() > 2 { ZEICHEN[zahl as usize & 63] as char } else { '=' });
    }
    aus
}

/// Was der Wirt auf den Schlüssel des Gasts antwortet: So zeigt er, dass er WebSockets versteht.
fn zusage(schluessel: &str) -> String {
    base64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", schluessel.trim()).as_bytes()))
}

// ---------------------------------------------------------------- die Rahmen

const WEITER: u8 = 0;
const TEXT: u8 = 1;
const BYTES: u8 = 2;
const ABSCHIED: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// Ein Rahmen vom Wirt an den Gast (ohne Maske, in einem Stück).
fn rahmen(art: u8, inhalt: &[u8]) -> Vec<u8> {
    let mut aus = Vec::with_capacity(inhalt.len() + 10);
    aus.push(0x80 | art);
    match inhalt.len() {
        0..=125 => aus.push(inhalt.len() as u8),
        126..=65535 => {
            aus.push(126);
            aus.extend_from_slice(&(inhalt.len() as u16).to_be_bytes());
        }
        _ => {
            aus.push(127);
            aus.extend_from_slice(&(inhalt.len() as u64).to_be_bytes());
        }
    }
    aus.extend_from_slice(inhalt);
    aus
}

/// Warum das Lesen aufgehört hat.
#[derive(Debug, PartialEq)]
enum Schluss {
    /// Die Verbindung ist weg oder es kommt nichts mehr.
    Weg,
    /// Der Gast hat sich verabschiedet.
    Abschied,
    /// Der Gast hält sich nicht an die Regeln (Code 1002) oder schickt zu viel (1009).
    Verstoss(u16),
}

/// Füllt `ziel` ganz. Die Verbindung wartet beim Lesen nur kurz ([`WARTEN`]): Kommt in der Zeit
/// nichts, wird `weiter` gefragt, ob es noch jemanden interessiert. So hört ein Leser auf, wenn
/// der Wirt inzwischen zugemacht hat (unter Windows weckt das Zumachen allein ihn nicht).
fn genau(lesen: &mut impl Read, ziel: &mut [u8], weiter: &dyn Fn() -> bool) -> Result<(), Schluss> {
    let mut da = 0;
    while da < ziel.len() {
        match lesen.read(&mut ziel[da..]) {
            Ok(0) => return Err(Schluss::Weg),
            Ok(anzahl) => da += anzahl,
            Err(fehler)
                if matches!(
                    fehler.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted
                ) =>
            {
                if !weiter() {
                    return Err(Schluss::Weg);
                }
            }
            Err(_) => return Err(Schluss::Weg),
        }
    }
    Ok(())
}

/// So lange wartet ein Leser am Stück, bevor er nachsieht, ob der Sockn noch offen ist.
const WARTEN: Duration = Duration::from_millis(200);

/// Liest einen Rahmen vom Gast: ob er der letzte seiner Nachricht ist, seine Art, sein Inhalt.
/// `platz` ist, wie viele Bytes der Inhalt höchstens haben darf.
fn rahmen_lesen(lesen: &mut impl Read, platz: usize, weiter: &dyn Fn() -> bool) -> Result<(bool, u8, Vec<u8>), Schluss> {
    let mut kopf = [0u8; 2];
    genau(lesen, &mut kopf, weiter)?;
    let (letzter, art) = (kopf[0] & 0x80 != 0, kopf[0] & 0x0F);
    // Die drei Bits dazwischen sind für Erweiterungen; ausgemacht ist keine.
    if kopf[0] & 0x70 != 0 {
        return Err(Schluss::Verstoss(1002));
    }
    // Was vom Gast kommt, muss maskiert sein.
    if kopf[1] & 0x80 == 0 {
        return Err(Schluss::Verstoss(1002));
    }
    let laenge = match kopf[1] & 0x7F {
        126 => {
            let mut zwei = [0u8; 2];
            genau(lesen, &mut zwei, weiter)?;
            u16::from_be_bytes(zwei) as u64
        }
        127 => {
            let mut acht = [0u8; 8];
            genau(lesen, &mut acht, weiter)?;
            u64::from_be_bytes(acht)
        }
        kurz => kurz as u64,
    };
    // Ping, Pong und Abschied sind kurz und kommen in einem Stück.
    if art >= 8 && (laenge > 125 || !letzter) {
        return Err(Schluss::Verstoss(1002));
    }
    if laenge > platz as u64 {
        return Err(Schluss::Verstoss(1009));
    }
    let mut maske = [0u8; 4];
    genau(lesen, &mut maske, weiter)?;
    let mut inhalt = vec![0u8; laenge as usize];
    genau(lesen, &mut inhalt, weiter)?;
    for (i, byte) in inhalt.iter_mut().enumerate() {
        *byte ^= maske[i % 4];
    }
    Ok((letzter, art, inhalt))
}

/// Liest die nächste ganze Nachricht (auch wenn sie in mehreren Rahmen kommt). Was dazwischen
/// zu beantworten ist (ein Ping), geht über `antworte` hinaus.
fn nachricht_lesen(
    lesen: &mut impl Read,
    hoechstens: usize,
    weiter: &dyn Fn() -> bool,
    mut antworte: impl FnMut(Vec<u8>),
) -> Result<Vec<u8>, Schluss> {
    let mut nachricht: Option<Vec<u8>> = None;
    loop {
        let schon = nachricht.as_ref().map_or(0, Vec::len);
        let (letzter, art, inhalt) = rahmen_lesen(lesen, hoechstens.saturating_sub(schon).max(125), weiter)?;
        match art {
            PING => antworte(rahmen(PONG, &inhalt)),
            PONG => {}
            ABSCHIED => return Err(Schluss::Abschied),
            TEXT | BYTES if nachricht.is_none() => nachricht = Some(inhalt),
            WEITER if nachricht.is_some() => nachricht.as_mut().unwrap().extend_from_slice(&inhalt),
            _ => return Err(Schluss::Verstoss(1002)),
        }
        if art < 8 {
            if nachricht.as_ref().is_some_and(|n| n.len() > hoechstens) {
                return Err(Schluss::Verstoss(1009));
            }
            if letzter {
                return Ok(nachricht.take().unwrap_or_default());
            }
        }
    }
}

impl Sockn {
    fn schick(&self, rahmen: &[u8]) -> bool {
        let mut schreiben = sperre(&self.schreiben);
        schreiben.write_all(rahmen).and_then(|()| schreiben.flush()).is_ok()
    }

    /// Schickt den Abschied (einmal) und macht die Verbindung zu. Wer gerade beim Lesen wartet,
    /// wacht davon auf.
    fn zumachen(&self, code: u16) {
        if !self.verabschiedet.swap(true, Ordering::SeqCst) {
            self.schick(&rahmen(ABSCHIED, &code.to_be_bytes()));
        }
        let _ = self.griff.shutdown(Shutdown::Both);
    }
}

// ------------------------------------------------------------- für den Wirt

/// Sagt dem Gast zu und führt die Verbindung ab jetzt als Sockn. `false` heißt: Die Verbindung
/// gibt es nicht mehr, oder die Zusage ging nicht hinaus.
///
/// # Safety
/// `schluessel` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_netz_sockn_auf(nummer: i64, schluessel: *const TextKopf) -> bool {
    let schluessel = unsafe { text_von(schluessel) };
    let Some(mut verbindung) = VERBINDUNGEN.nimm(nummer) else { return false };
    let zusage = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        zusage(&schluessel)
    );
    if verbindung.schreiben.write_all(zusage.as_bytes()).and_then(|()| verbindung.schreiben.flush()).is_err() {
        return false;
    }
    let Ok(griff) = verbindung.schreiben.try_clone() else { return false };
    // Ein Gast am Sockn darf schweigen, solange er will: Der Leser wartet in kurzen Stücken.
    // (Die Wartezeit gehört unter Windows zum einzelnen Griff: Sie muss an dem stehen, der liest.)
    let _ = verbindung.lesen.get_ref().set_read_timeout(Some(WARTEN));
    let neu = Sockn {
        lesen: Mutex::new(verbindung.lesen),
        schreiben: Mutex::new(verbindung.schreiben),
        griff,
        verabschiedet: AtomicBool::new(false),
    };
    sperre(&SOCKN).insert(nummer, Arc::new(neu));
    true
}

/// Wartet auf die nächste Nachricht des Gasts und gibt sie als Text zurück. Null heißt: Er ist
/// weg (hat sich verabschiedet, die Verbindung ist gerissen, oder der Wirt hat zugemacht).
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_sockn_lesen(nummer: i64, hoechstens: i64) -> *mut TextKopf {
    let Some(sockn) = sockn(nummer) else { return std::ptr::null_mut() };
    let hoechstens = hoechstens.clamp(125, 1 << 30) as usize;
    let gelesen = {
        let mut lesen = sperre(&sockn.lesen);
        let weiter = || !sockn.verabschiedet.load(Ordering::SeqCst);
        nachricht_lesen(&mut *lesen, hoechstens, &weiter, |pong| {
            sockn.schick(&pong);
        })
    };
    match gelesen {
        Ok(nachricht) => neuer_text(String::from_utf8_lossy(&nachricht).as_bytes()),
        Err(schluss) => {
            sockn.zumachen(match schluss {
                Schluss::Verstoss(code) => code,
                _ => 1000,
            });
            std::ptr::null_mut()
        }
    }
}

/// `sockn_schick(wer, inhalt)`: schickt dem Gast einen Text. `false`: Er ist nicht mehr da.
///
/// # Safety
/// `inhalt` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_netz_sockn_schicken(nummer: i64, inhalt: *const TextKopf) -> bool {
    let Some(sockn) = sockn(nummer) else { return false };
    if sockn.verabschiedet.load(Ordering::SeqCst) {
        return false;
    }
    sockn.schick(&rahmen(TEXT, unsafe { bytes(inhalt) }))
}

/// `sockn_zua(wer)`: verabschiedet den Gast und macht zu. Der Thread, der auf seine nächste
/// Nachricht wartet, bekommt dann "weg".
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_sockn_zu(nummer: i64) {
    if let Some(sockn) = sockn(nummer) {
        sockn.zumachen(1000);
    }
}

/// Räumt den Sockn weg, nachdem sein Leser fertig ist.
#[unsafe(no_mangle)]
pub extern "C" fn oida_netz_sockn_weg(nummer: i64) {
    if let Some(sockn) = sperre(&SOCKN).remove(&nummer) {
        sockn.zumachen(1000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Rahmen, wie ihn ein Gast schickt: mit Maske.
    fn vom_gast(letzter: bool, art: u8, inhalt: &[u8]) -> Vec<u8> {
        let maske = [0x37, 0xfa, 0x21, 0x3d];
        let mut aus = vec![if letzter { 0x80 } else { 0 } | art];
        match inhalt.len() {
            0..=125 => aus.push(0x80 | inhalt.len() as u8),
            126..=65535 => {
                aus.push(0x80 | 126);
                aus.extend_from_slice(&(inhalt.len() as u16).to_be_bytes());
            }
            _ => {
                aus.push(0x80 | 127);
                aus.extend_from_slice(&(inhalt.len() as u64).to_be_bytes());
            }
        }
        aus.extend_from_slice(&maske);
        aus.extend(inhalt.iter().enumerate().map(|(i, b)| b ^ maske[i % 4]));
        aus
    }

    #[test]
    fn handschlag() {
        // Die Werte aus RFC 3174 und RFC 4648.
        let hex = |b: [u8; 20]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(sha1(&[b'a'; 1000])), "291e9a6c66994949b57ba5e650361e98fc36b1ba");
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        // Das Beispiel aus RFC 6455.
        assert_eq!(zusage("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn rahmen_hin_und_zurueck() {
        assert_eq!(rahmen(TEXT, b"Hello"), [0x81, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f]);
        assert_eq!(rahmen(TEXT, &[b'x'; 300])[..4], [0x81, 126, 1, 44]);
        assert_eq!(rahmen(BYTES, &vec![0; 70000])[..10], [0x82, 127, 0, 0, 0, 0, 0, 1, 0x11, 0x70]);
        // Das maskierte "Hello" aus RFC 6455.
        let mut gast: &[u8] = &[0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
        assert_eq!(rahmen_lesen(&mut gast, 100, &|| true), Ok((true, TEXT, b"Hello".to_vec())));
        for laenge in [0, 125, 126, 65535, 65536] {
            let inhalt = vec![b'o'; laenge];
            let roh = vom_gast(true, TEXT, &inhalt);
            assert_eq!(rahmen_lesen(&mut &roh[..], 100_000, &|| true), Ok((true, TEXT, inhalt)));
        }
        // Ohne Maske, mit einem Bit für Erweiterungen, zu lang, abgerissen.
        assert_eq!(rahmen_lesen(&mut &[0x81, 0x01, b'x'][..], 100, &|| true), Err(Schluss::Verstoss(1002)));
        assert_eq!(rahmen_lesen(&mut &[0xC1, 0x80, 0, 0, 0, 0][..], 100, &|| true), Err(Schluss::Verstoss(1002)));
        assert_eq!(rahmen_lesen(&mut &vom_gast(true, TEXT, &[0; 200])[..], 100, &|| true), Err(Schluss::Verstoss(1009)));
        assert_eq!(rahmen_lesen(&mut &vom_gast(true, TEXT, b"servas")[..5], 100, &|| true), Err(Schluss::Weg));
        assert_eq!(rahmen_lesen(&mut &vom_gast(true, PING, &[0; 126])[..], 1000, &|| true), Err(Schluss::Verstoss(1002)));
    }

    #[test]
    fn nachrichten_in_stuecken() {
        // Eine Nachricht in drei Rahmen, dazwischen ein Ping: Der wird beantwortet.
        let mut roh = vom_gast(false, TEXT, "Grü".as_bytes());
        roh.extend(vom_gast(true, PING, b"do?"));
        roh.extend(vom_gast(false, WEITER, "ß ".as_bytes()));
        roh.extend(vom_gast(true, WEITER, b"di"));
        roh.extend(vom_gast(true, TEXT, b"zweite"));
        roh.extend(vom_gast(true, ABSCHIED, &1000u16.to_be_bytes()));
        let mut lesen = &roh[..];
        let mut pongs = Vec::new();
        assert_eq!(nachricht_lesen(&mut lesen, 1000, &|| true, |p| pongs.push(p)), Ok("Grüß di".as_bytes().to_vec()));
        assert_eq!(pongs, vec![rahmen(PONG, b"do?")]);
        assert_eq!(nachricht_lesen(&mut lesen, 1000, &|| true, |_| {}), Ok(b"zweite".to_vec()));
        assert_eq!(nachricht_lesen(&mut lesen, 1000, &|| true, |_| {}), Err(Schluss::Abschied));
        assert_eq!(nachricht_lesen(&mut lesen, 1000, &|| true, |_| {}), Err(Schluss::Weg));
        // Eine Fortsetzung ohne Anfang, ein neuer Anfang mitten in einer Nachricht, zu viel in Stücken.
        assert_eq!(nachricht_lesen(&mut &vom_gast(true, WEITER, b"x")[..], 1000, &|| true, |_| {}), Err(Schluss::Verstoss(1002)));
        let mut roh = vom_gast(false, TEXT, b"a");
        roh.extend(vom_gast(true, TEXT, b"b"));
        assert_eq!(nachricht_lesen(&mut &roh[..], 1000, &|| true, |_| {}), Err(Schluss::Verstoss(1002)));
        let mut roh = vom_gast(false, TEXT, &[b'a'; 200]);
        roh.extend(vom_gast(true, WEITER, &[b'b'; 200]));
        assert_eq!(nachricht_lesen(&mut &roh[..], 300, &|| true, |_| {}), Err(Schluss::Verstoss(1009)));
    }
}
