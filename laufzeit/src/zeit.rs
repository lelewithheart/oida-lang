//! Datum und Uhrzeit (für `BRAUCH zeit OIDA`).
//!
//! Eine Zeit ist in OIDA eine Struktur aus Jahr, Monat, Tag, Stunde, Minute, Sekunde und
//! Millisekunde: das, was am Kalender und auf der Uhr steht, ohne Zeitzone. Hier wird damit als
//! eine einzige Zahl gerechnet, den **Millisekunden seit dem 1.1.1970 um 0 Uhr auf dieser Uhr**
//! (im Folgenden "Stand"). Nur drei Dinge fragen das System: wie spät es ist, um wie viel die
//! Uhr hier der Weltzeit (UTC) voraus ist, und die Stoppuhr.
//!
//! Für Tests lässt sich beides festlegen, damit überall dasselbe herauskommt:
//! `OIDA_ZEIT_JETZT` (Millisekunden seit 1970 in Weltzeit) und `OIDA_ZEIT_VERSATZ` (Minuten,
//! um die die Uhr hier vorgeht; dann gibt es auch keine Sommerzeit).

use super::{TextKopf, bytes, neuer_text};

const TAG: i64 = 86_400_000;
/// Was `oida_zeit_lesen` zurückgibt, wenn der Text keine Zeit ist.
const KEINE: i64 = i64::MIN;

const MONATE: [&str; 12] =
    ["Jänner", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
const WOCHENTAGE: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];

// ------------------------------------------------------------ der Kalender

/// Die Tage vom 1.1.1970 bis zu diesem Datum (nach Howard Hinnant, "days_from_civil").
fn tage_bis(jahr: i64, monat: i64, tag: i64) -> i64 {
    let j = if monat <= 2 { jahr - 1 } else { jahr };
    let aera = j.div_euclid(400);
    let jahr_der_aera = j.rem_euclid(400);
    let tag_im_jahr = (153 * (if monat > 2 { monat - 3 } else { monat + 9 }) + 2) / 5 + tag - 1;
    let tag_der_aera = jahr_der_aera * 365 + jahr_der_aera / 4 - jahr_der_aera / 100 + tag_im_jahr;
    aera * 146_097 + tag_der_aera - 719_468
}

/// Das Datum zu so vielen Tagen seit dem 1.1.1970: (Jahr, Monat, Tag).
fn datum_von(tage: i64) -> (i64, i64, i64) {
    let z = tage + 719_468;
    let aera = z.div_euclid(146_097);
    let tag_der_aera = z.rem_euclid(146_097);
    let jahr_der_aera = (tag_der_aera - tag_der_aera / 1460 + tag_der_aera / 36_524 - tag_der_aera / 146_096) / 365;
    let tag_im_jahr = tag_der_aera - (365 * jahr_der_aera + jahr_der_aera / 4 - jahr_der_aera / 100);
    let m = (5 * tag_im_jahr + 2) / 153;
    let tag = tag_im_jahr - (153 * m + 2) / 5 + 1;
    let monat = if m < 10 { m + 3 } else { m - 9 };
    let jahr = jahr_der_aera + aera * 400 + i64::from(monat <= 2);
    (jahr, monat, tag)
}

fn schaltjahr(jahr: i64) -> bool {
    jahr % 4 == 0 && (jahr % 100 != 0 || jahr % 400 == 0)
}

fn tage_im_monat(jahr: i64, monat: i64) -> i64 {
    match monat {
        2 => 28 + i64::from(schaltjahr(jahr)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Jahr und Monat, wenn der Monat über 12 oder unter 1 hinausläuft (Monat 14 ist der Februar danach).
fn monat_richten(jahr: i64, monat: i64) -> (i64, i64) {
    (jahr.saturating_add((monat - 1).div_euclid(12)), (monat - 1).rem_euclid(12) + 1)
}

/// Der Stand zu einem Datum und einer Uhrzeit. Was über den Rand hinausgeht, zählt weiter:
/// der 32. Jänner ist der 1. Februar, Stunde 25 ist 1 Uhr am Tag darauf.
fn stand_von(jahr: i64, monat: i64, tag: i64, stunde: i64, minute: i64, sekunde: i64, millis: i64) -> i64 {
    // Weit außerhalb von allem, was ein Kalender braucht, wird nicht mehr gerechnet (sonst läuft die Zahl über).
    let grenze = 300_000_000;
    if [jahr, monat, tag, stunde, minute, sekunde].iter().any(|w| w.abs() > grenze) || millis.abs() > grenze * 1000 {
        return 0;
    }
    let (jahr, monat) = monat_richten(jahr, monat);
    let tage = tage_bis(jahr, monat, 1) + tag - 1;
    tage * TAG + stunde * 3_600_000 + minute * 60_000 + sekunde * 1000 + millis
}

/// Die Teile eines Stands: (Jahr, Monat, Tag, Stunde, Minute, Sekunde, Millisekunde).
fn teile(stand: i64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let (tage, rest) = (stand.div_euclid(TAG), stand.rem_euclid(TAG));
    let (jahr, monat, tag) = datum_von(tage);
    (jahr, monat, tag, rest / 3_600_000, rest / 60_000 % 60, rest / 1000 % 60, rest % 1000)
}

/// Der Wochentag: 1 ist Montag, 7 ist Sonntag. (Der 1.1.1970 war ein Donnerstag.)
fn wochentag(stand: i64) -> i64 {
    (stand.div_euclid(TAG) + 3).rem_euclid(7) + 1
}

/// `wos`: 0 Jahr, 1 Monat, 2 Tag, 3 Stunde, 4 Minute, 5 Sekunde, 6 Millisekunde, 7 Wochentag
/// (1 = Montag), 8 der wievielte Tag im Jahr, 9 wie viele Tage der Monat hat.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_teil(stand: i64, wos: i64) -> i64 {
    let (jahr, monat, tag, stunde, minute, sekunde, millis) = teile(stand);
    match wos {
        0 => jahr,
        1 => monat,
        2 => tag,
        3 => stunde,
        4 => minute,
        5 => sekunde,
        6 => millis,
        7 => wochentag(stand),
        8 => stand.div_euclid(TAG) - tage_bis(jahr, 1, 1) + 1,
        9 => tage_im_monat(jahr, monat),
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_bauen(jahr: i64, monat: i64, tag: i64, stunde: i64, minute: i64, sekunde: i64, millis: i64) -> i64 {
    stand_von(jahr, monat, tag, stunde, minute, sekunde, millis)
}

/// So viele Monate später (oder früher). Den Tag gibt es dort vielleicht nicht: Ein Monat nach
/// dem 31. Jänner ist der letzte Tag im Februar.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_plus_monate(stand: i64, monate: i64) -> i64 {
    let (jahr, monat, tag, ..) = teile(stand);
    if monate.abs() > 3_000_000_000 {
        return stand;
    }
    let (jahr, monat) = monat_richten(jahr, monat + monate);
    let tag = tag.min(tage_im_monat(jahr, monat));
    tage_bis(jahr, monat, tag) * TAG + stand.rem_euclid(TAG)
}

// ------------------------------------------------- die Uhr und die Zeitzone

fn aus_umgebung(name: &str) -> Option<i64> {
    std::env::var(name).ok()?.trim().parse().ok()
}

/// Wie spät es ist: Millisekunden seit dem 1.1.1970 in Weltzeit.
fn jetzt_welt() -> i64 {
    if let Some(fest) = aus_umgebung("OIDA_ZEIT_JETZT") {
        return fest;
    }
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(seither) => seither.as_millis() as i64,
        Err(davor) => -(davor.duration().as_millis() as i64),
    }
}

/// Um wie viele Millisekunden die Uhr hier der Weltzeit voraus ist, zu diesem Zeitpunkt (in Weltzeit).
fn versatz_welt(welt: i64) -> i64 {
    if let Some(minuten) = aus_umgebung("OIDA_ZEIT_VERSATZ") {
        return minuten * 60_000;
    }
    system::versatz_welt(welt).unwrap_or(0)
}

/// Dasselbe für einen Stand der Uhr hier. In der Stunde, die es bei der Umstellung auf die
/// Winterzeit zweimal gibt, entscheidet das System (üblich ist: die erste, noch Sommerzeit).
fn versatz_hier(stand: i64) -> i64 {
    if let Some(minuten) = aus_umgebung("OIDA_ZEIT_VERSATZ") {
        return minuten * 60_000;
    }
    system::versatz_hier(stand).unwrap_or(0)
}

#[cfg(windows)]
mod system {
    use super::{stand_von, teile};

    /// SYSTEMTIME von Windows.
    #[repr(C)]
    #[derive(Default)]
    struct Systemzeit {
        jahr: u16,
        monat: u16,
        wochentag: u16,
        tag: u16,
        stunde: u16,
        minute: u16,
        sekunde: u16,
        millis: u16,
    }

    unsafe extern "system" {
        fn SystemTimeToTzSpecificLocalTimeEx(zone: *const u8, welt: *const Systemzeit, hier: *mut Systemzeit) -> i32;
        fn TzSpecificLocalTimeToSystemTimeEx(zone: *const u8, hier: *const Systemzeit, welt: *mut Systemzeit) -> i32;
    }

    /// Windows kennt nur die Jahre 1601 bis 30827.
    fn zu_windows(stand: i64) -> Option<Systemzeit> {
        let (jahr, monat, tag, stunde, minute, sekunde, millis) = teile(stand);
        if !(1601..=30_827).contains(&jahr) {
            return None;
        }
        Some(Systemzeit {
            jahr: jahr as u16,
            monat: monat as u16,
            wochentag: 0,
            tag: tag as u16,
            stunde: stunde as u16,
            minute: minute as u16,
            sekunde: sekunde as u16,
            millis: millis as u16,
        })
    }

    fn von_windows(z: &Systemzeit) -> i64 {
        stand_von(z.jahr.into(), z.monat.into(), z.tag.into(), z.stunde.into(), z.minute.into(), z.sekunde.into(), z.millis.into())
    }

    pub fn versatz_welt(welt: i64) -> Option<i64> {
        let ein = zu_windows(welt)?;
        let mut aus = Systemzeit::default();
        // Ohne Zeitzone: die, die am Rechner eingestellt ist, mit den Regeln des jeweiligen Jahres.
        let gut = unsafe { SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &ein, &mut aus) };
        (gut != 0).then(|| von_windows(&aus) - welt)
    }

    pub fn versatz_hier(stand: i64) -> Option<i64> {
        let ein = zu_windows(stand)?;
        let mut aus = Systemzeit::default();
        let gut = unsafe { TzSpecificLocalTimeToSystemTimeEx(std::ptr::null(), &ein, &mut aus) };
        (gut != 0).then(|| stand - von_windows(&aus))
    }
}

#[cfg(not(windows))]
mod system {
    use super::teile;
    use std::ffi::{c_char, c_int, c_long};

    /// `struct tm` der C-Bibliothek (glibc und musl haben hinten den Versatz und den Namen der Zone).
    #[repr(C)]
    struct Tm {
        sekunde: c_int,
        minute: c_int,
        stunde: c_int,
        tag: c_int,
        monat: c_int,
        jahr: c_int,
        wochentag: c_int,
        tag_im_jahr: c_int,
        sommerzeit: c_int,
        versatz: c_long,
        zone: *const c_char,
    }

    unsafe extern "C" {
        fn localtime_r(zeit: *const i64, tm: *mut Tm) -> *mut Tm;
        fn mktime(tm: *mut Tm) -> i64;
    }

    fn leer() -> Tm {
        Tm { sekunde: 0, minute: 0, stunde: 0, tag: 0, monat: 0, jahr: 0, wochentag: 0, tag_im_jahr: 0, sommerzeit: 0, versatz: 0, zone: std::ptr::null() }
    }

    pub fn versatz_welt(welt: i64) -> Option<i64> {
        let sekunden = welt.div_euclid(1000);
        let mut tm = leer();
        let gut = unsafe { localtime_r(&sekunden, &mut tm) };
        (!gut.is_null()).then(|| i64::from(tm.versatz) * 1000)
    }

    pub fn versatz_hier(stand: i64) -> Option<i64> {
        let (jahr, monat, tag, stunde, minute, sekunde, _) = teile(stand);
        let jahr = c_int::try_from(jahr - 1900).ok()?;
        let mut tm = leer();
        tm.jahr = jahr;
        tm.monat = monat as c_int - 1;
        tm.tag = tag as c_int;
        tm.stunde = stunde as c_int;
        tm.minute = minute as c_int;
        tm.sekunde = sekunde as c_int;
        // -1: Die C-Bibliothek findet selbst heraus, ob an dem Tag Sommerzeit ist.
        tm.sommerzeit = -1;
        let welt = unsafe { mktime(&mut tm) };
        // -1 heißt "geht nicht", ist aber auch die Sekunde vor 1970; die liest localtime_r oben richtig.
        if welt == -1 {
            return versatz_welt(stand);
        }
        Some(stand.div_euclid(1000) * 1000 - welt * 1000)
    }
}

/// `jetzt()`: der Stand der Uhr hier.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_jetzt() -> i64 {
    let welt = jetzt_welt();
    welt + versatz_welt(welt)
}

/// `jetzt_utc()`: der Stand der Uhr in Weltzeit.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_jetzt_welt() -> i64 {
    jetzt_welt()
}

/// Aus einem Stand hier die Millisekunden seit 1970 in Weltzeit.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_zu_welt(stand: i64) -> i64 {
    stand - versatz_hier(stand)
}

/// Aus Millisekunden seit 1970 in Weltzeit der Stand hier.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_von_welt(welt: i64) -> i64 {
    welt + versatz_welt(welt)
}

/// `stoppuhr()`: Millisekunden seit dem ersten Aufruf in diesem Programm. Läuft immer vorwärts,
/// auch wenn jemand die Uhr des Rechners verstellt; zum Messen, wie lange etwas dauert.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_stoppuhr() -> i64 {
    static ANFANG: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    ANFANG.get_or_init(std::time::Instant::now).elapsed().as_millis() as i64
}

// ------------------------------------------------------------------ als Text

/// Macht aus einem Stand einen Text nach einem Muster:
///
/// | im Muster | wird zu                         |
/// |-----------|---------------------------------|
/// | `JJJJ`, `JJ` | Jahr: 2026, 26               |
/// | `MMMM`, `MMM`, `MM`, `M` | Monat: November, Nov, 11 (mit 0 davor), 11 |
/// | `TT`, `T` | Tag: 05, 5                      |
/// | `WWWW`, `WW` | Wochentag: Samstag, Sa       |
/// | `hh`, `h` | Stunde: 07, 7                   |
/// | `mm`      | Minute: 03                      |
/// | `ss`      | Sekunde: 09                     |
/// | `SSS`     | Millisekunde: 042               |
///
/// Alles andere bleibt, wie es ist. Was zwischen `'` steht, auch: `'um' hh:mm 'Uhr'`.
fn als_text(stand: i64, muster: &str) -> String {
    let (jahr, monat, tag, stunde, minute, sekunde, millis) = teile(stand);
    let zeichen: Vec<char> = muster.chars().collect();
    let mut aus = String::new();
    let mut i = 0;
    while i < zeichen.len() {
        let c = zeichen[i];
        if c == '\'' {
            // Bis zum nächsten ' wörtlich; zwei '' hintereinander sind ein '.
            i += 1;
            while i < zeichen.len() {
                if zeichen[i] == '\'' {
                    if zeichen.get(i + 1) == Some(&'\'') {
                        aus.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                aus.push(zeichen[i]);
                i += 1;
            }
            i += 1;
            continue;
        }
        let gleiche = zeichen[i..].iter().take_while(|z| **z == c).count();
        let (laenge, teil) = match (c, gleiche) {
            ('J', 4..) => (4, format!("{jahr:04}")),
            ('J', 2..) => (2, format!("{:02}", jahr.rem_euclid(100))),
            ('M', 4..) => (4, MONATE[monat as usize - 1].to_string()),
            ('M', 3) => (3, MONATE[monat as usize - 1].chars().take(3).collect()),
            ('M', 2) => (2, format!("{monat:02}")),
            ('M', 1) => (1, monat.to_string()),
            ('T', 2..) => (2, format!("{tag:02}")),
            ('T', 1) => (1, tag.to_string()),
            ('W', 4..) => (4, WOCHENTAGE[wochentag(stand) as usize - 1].to_string()),
            ('W', 2..) => (2, WOCHENTAGE[wochentag(stand) as usize - 1].chars().take(2).collect()),
            ('h', 2..) => (2, format!("{stunde:02}")),
            ('h', 1) => (1, stunde.to_string()),
            ('m', 2..) => (2, format!("{minute:02}")),
            ('s', 2..) => (2, format!("{sekunde:02}")),
            ('S', 3..) => (3, format!("{millis:03}")),
            _ => (1, c.to_string()),
        };
        aus.push_str(&teil);
        i += laenge;
    }
    aus
}

/// # Safety
/// `muster` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_zeit_text(stand: i64, muster: *const TextKopf) -> *mut TextKopf {
    let muster = String::from_utf8_lossy(unsafe { bytes(muster) });
    neuer_text(als_text(stand, &muster).as_bytes())
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_monatsname(monat: i64) -> *mut TextKopf {
    neuer_text(MONATE.get((monat - 1) as usize).copied().unwrap_or("").as_bytes())
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_zeit_wochentagsname(tag: i64) -> *mut TextKopf {
    neuer_text(WOCHENTAGE.get((tag - 1) as usize).copied().unwrap_or("").as_bytes())
}

/// Liest ganze Zahlen aus einem Text, getrennt durch feste Zeichen: `zahlen("28.11.2026", '.')`.
fn zahlen(text: &str, trenner: char) -> Option<Vec<i64>> {
    text.split(trenner)
        .map(|stueck| {
            let nur_ziffern = !stueck.is_empty() && stueck.len() <= 9 && stueck.bytes().all(|b| b.is_ascii_digit());
            nur_ziffern.then(|| stueck.parse().ok()).flatten()
        })
        .collect()
}

/// Liest eine Zeit aus einem Text. Es gehen:
///
/// - `2026-11-28`, `2026-11-28 22:15`, `2026-11-28 22:15:03`, `2026-11-28T22:15:03.250`
/// - dasselbe mit einer Zeitzone dahinter (`Z`, `+01:00`, `-0500`): Dann wird auf die Uhr hier umgerechnet.
/// - `28.11.2026`, `28.11.2026 22:15`, `28.11.2026 22:15:03`
///
/// Ein Datum, das es nicht gibt (31.2.), ist keine Zeit.
fn lesen(text: &str) -> Option<i64> {
    let text = text.trim();
    // Hinten die Zeitzone, wenn eine dasteht.
    let (text, zone) = if let Some(vorne) = text.strip_suffix(['Z', 'z']) {
        (vorne, Some(0))
    } else if let Some(stelle) = text.rfind(['+', '-']).filter(|s| text[..*s].contains(':')) {
        let (vorne, hinten) = text.split_at(stelle);
        let ziffern: String = hinten[1..].chars().filter(|c| *c != ':').collect();
        if ziffern.len() != 4 || !ziffern.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let minuten = ziffern[..2].parse::<i64>().ok()? * 60 + ziffern[2..].parse::<i64>().ok()?;
        (vorne, Some(if hinten.starts_with('-') { -minuten } else { minuten } * 60_000))
    } else {
        (text, None)
    };
    // Datum und Uhrzeit: getrennt durch ein Leerzeichen oder ein T.
    let (datum, uhrzeit) = match text.find([' ', 'T', 't']) {
        Some(stelle) => (&text[..stelle], Some(text[stelle + 1..].trim_start())),
        None => (text, None),
    };
    let (jahr, monat, tag) = if datum.contains('-') {
        let teile = zahlen(datum, '-')?;
        (teile.len() == 3).then(|| (teile[0], teile[1], teile[2]))?
    } else {
        let teile = zahlen(datum, '.')?;
        (teile.len() == 3).then(|| (teile[2], teile[1], teile[0]))?
    };
    let (mut stunde, mut minute, mut sekunde, mut millis) = (0, 0, 0, 0);
    if let Some(uhrzeit) = uhrzeit {
        // Hinter einem Punkt oder Beistrich: Bruchteile der Sekunde.
        let (ganz, bruch) = match uhrzeit.find(['.', ',']) {
            Some(stelle) => (&uhrzeit[..stelle], Some(&uhrzeit[stelle + 1..])),
            None => (uhrzeit, None),
        };
        let teile = zahlen(ganz, ':')?;
        if teile.len() < 2 || teile.len() > 3 || (bruch.is_some() && teile.len() != 3) {
            return None;
        }
        (stunde, minute) = (teile[0], teile[1]);
        sekunde = teile.get(2).copied().unwrap_or(0);
        if let Some(bruch) = bruch {
            if bruch.is_empty() || bruch.len() > 9 || !bruch.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            // ".5" ist eine halbe Sekunde, ".250" eine Viertelsekunde; mehr als drei Stellen fallen weg.
            let drei: String = bruch.chars().chain("00".chars()).take(3).collect();
            millis = drei.parse().ok()?;
        }
    } else if zone.is_some() {
        return None;
    }
    let passt = (1..=12).contains(&monat)
        && tag >= 1
        && tag <= tage_im_monat(jahr, monat)
        && (0..=23).contains(&stunde)
        && (0..=59).contains(&minute)
        && (0..=59).contains(&sekunde);
    if !passt {
        return None;
    }
    let stand = stand_von(jahr, monat, tag, stunde, minute, sekunde, millis);
    Some(match zone {
        // Der Text meint einen Zeitpunkt in einer bestimmten Zone: von dort in Weltzeit, dann auf die Uhr hier.
        Some(versatz) => {
            let welt = stand - versatz;
            welt + versatz_welt(welt)
        }
        None => stand,
    })
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_zeit_lesbar(text: *const TextKopf) -> bool {
    lesen(&String::from_utf8_lossy(unsafe { bytes(text) })).is_some()
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_zeit_lesen(text: *const TextKopf) -> i64 {
    lesen(&String::from_utf8_lossy(unsafe { bytes(text) })).unwrap_or(KEINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kalender_hin_und_zurueck() {
        assert_eq!(tage_bis(1970, 1, 1), 0);
        assert_eq!(tage_bis(2026, 11, 28), 20_785);
        assert_eq!(datum_von(20_785), (2026, 11, 28));
        assert_eq!(datum_von(-1), (1969, 12, 31));
        assert_eq!(tage_bis(2000, 3, 1) - tage_bis(2000, 2, 28), 2); // 2000 war ein Schaltjahr
        assert_eq!(tage_bis(1900, 3, 1) - tage_bis(1900, 2, 28), 1); // 1900 nicht
        // Jeder Tag von 1600 bis 2400 kommt wieder so heraus, wie er hineingeht, und einer folgt auf den anderen.
        let mut tage = tage_bis(1600, 1, 1);
        for jahr in 1600..=2400 {
            for monat in 1..=12 {
                for tag in 1..=tage_im_monat(jahr, monat) {
                    assert_eq!(tage_bis(jahr, monat, tag), tage, "{tag}.{monat}.{jahr}");
                    assert_eq!(datum_von(tage), (jahr, monat, tag));
                    tage += 1;
                }
            }
        }
    }

    #[test]
    fn teile_und_wochentage() {
        let stand = stand_von(2026, 11, 28, 22, 15, 3, 250);
        assert_eq!(teile(stand), (2026, 11, 28, 22, 15, 3, 250));
        assert_eq!(oida_zeit_teil(stand, 7), 6); // ein Samstag
        assert_eq!(oida_zeit_teil(stand, 8), 332);
        assert_eq!(oida_zeit_teil(stand, 9), 30);
        assert_eq!(wochentag(0), 4); // 1.1.1970: Donnerstag
        assert_eq!(wochentag(stand_von(2024, 2, 29, 0, 0, 0, 0)), 4);
        // Vor 1970 geht es genauso.
        let frueher = stand_von(1969, 7, 20, 20, 17, 40, 0);
        assert!(frueher < 0);
        assert_eq!(teile(frueher), (1969, 7, 20, 20, 17, 40, 0));
        assert_eq!(wochentag(frueher), 7); // die Mondlandung war an einem Sonntag
        // Über den Rand hinaus zählt es weiter.
        assert_eq!(teile(stand_von(2026, 1, 32, 25, 61, 61, 1001)), (2026, 2, 2, 2, 2, 2, 1));
        assert_eq!(teile(stand_von(2026, 14, 0, 0, 0, 0, 0)), (2027, 1, 31, 0, 0, 0, 0));
        assert_eq!(teile(stand_von(2026, 0, 1, -1, 0, 0, 0)), (2025, 11, 30, 23, 0, 0, 0));
        // Unsinnig große Zahlen bringen nichts zum Überlaufen.
        assert_eq!(stand_von(i64::MAX, 1, 1, 0, 0, 0, 0), 0);
        assert_eq!(oida_zeit_plus_monate(stand, i64::MAX), stand);
    }

    #[test]
    fn monate_dazu() {
        let ende_jaenner = stand_von(2026, 1, 31, 12, 30, 0, 0);
        assert_eq!(teile(oida_zeit_plus_monate(ende_jaenner, 1)), (2026, 2, 28, 12, 30, 0, 0));
        assert_eq!(teile(oida_zeit_plus_monate(ende_jaenner, 2)), (2026, 3, 31, 12, 30, 0, 0));
        assert_eq!(teile(oida_zeit_plus_monate(ende_jaenner, 13)), (2027, 2, 28, 12, 30, 0, 0));
        assert_eq!(teile(oida_zeit_plus_monate(ende_jaenner, -2)), (2025, 11, 30, 12, 30, 0, 0));
        // Ein Jahr nach dem Schalttag ist der 28. Februar.
        let schalttag = stand_von(2024, 2, 29, 0, 0, 0, 0);
        assert_eq!(teile(oida_zeit_plus_monate(schalttag, 12)), (2025, 2, 28, 0, 0, 0, 0));
        assert_eq!(teile(oida_zeit_plus_monate(schalttag, 48)), (2028, 2, 29, 0, 0, 0, 0));
    }

    #[test]
    fn muster() {
        let stand = stand_von(2026, 3, 7, 7, 3, 9, 42);
        assert_eq!(als_text(stand, "TT.MM.JJJJ hh:mm:ss"), "07.03.2026 07:03:09");
        assert_eq!(als_text(stand, "T.M.JJ h:mm"), "7.3.26 7:03");
        assert_eq!(als_text(stand, "WWWW, T. MMMM JJJJ"), "Samstag, 7. März 2026");
        assert_eq!(als_text(stand, "WW, T. MMM"), "Sa, 7. Mär");
        assert_eq!(als_text(stand, "JJJJ-MM-TT'T'hh:mm:ss.SSS"), "2026-03-07T07:03:09.042");
        assert_eq!(als_text(stand, "'um' h 'Uhr' mm, 's''is' WWWW"), "um 7 Uhr 03, s'is Samstag");
        // Einzelne Buchstaben, die nichts bedeuten, bleiben stehen.
        assert_eq!(als_text(stand, "m s S J x"), "m s S J x");
        assert_eq!(als_text(stand_von(2026, 1, 5, 0, 0, 0, 0), "MMMM MMM"), "Jänner Jän");
    }

    #[test]
    fn texte_lesen() {
        let stand = |j, m, t, h, mi, s, ms| Some(stand_von(j, m, t, h, mi, s, ms));
        assert_eq!(lesen("2026-11-28"), stand(2026, 11, 28, 0, 0, 0, 0));
        assert_eq!(lesen("  2026-11-28 22:15 "), stand(2026, 11, 28, 22, 15, 0, 0));
        assert_eq!(lesen("2026-11-28T22:15:03"), stand(2026, 11, 28, 22, 15, 3, 0));
        assert_eq!(lesen("2026-11-28 22:15:03.25"), stand(2026, 11, 28, 22, 15, 3, 250));
        assert_eq!(lesen("2026-11-28 22:15:03,1234"), stand(2026, 11, 28, 22, 15, 3, 123));
        assert_eq!(lesen("28.11.2026"), stand(2026, 11, 28, 0, 0, 0, 0));
        assert_eq!(lesen("7.3.2026 7:03"), stand(2026, 3, 7, 7, 3, 0, 0));
        assert_eq!(lesen("29.02.2024 23:59:59"), stand(2024, 2, 29, 23, 59, 59, 0));
        for unsinn in [
            "", "heute", "2026-11", "2026-11-28-01", "31.02.2026", "29.02.2025", "2026-13-01", "2026-00-10", "0.1.2026",
            "2026-11-28 24:00", "2026-11-28 12:60", "2026-11-28 12:00:60", "2026-11-28 12", "2026-11-28 12:00.5",
            "2026-11-28 12:00:00.", "2026-11-28 12:00:00+1", "2026-11-28Z", "28.11.2026x", "2026-1x-28", "-2026-11-28",
        ] {
            assert_eq!(lesen(unsinn), None, "{unsinn:?}");
        }
    }
}
