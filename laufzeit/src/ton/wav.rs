//! Macht aus einer WAV-Datei Töne zum Abspielen: 44100 Werte pro Sekunde, zwei Kanäle, 16 Bit.
//!
//! In einer WAV-Datei stehen die Töne ungepackt: Hier wird nur gelesen, wie (Kanäle, Rate, Bits),
//! und umgerechnet. Es gehen ganze Zahlen mit 8, 16, 24 und 32 Bit und Kommazahlen mit 32 und 64
//! Bit, mit einem Kanal oder zweien (von mehr Kanälen zählen die ersten zwei).

use super::mp3::{Kopf, zuschneiden};

/// Fängt die Datei wie eine WAV-Datei an?
pub(super) fn ist_wav(daten: &[u8]) -> bool {
    daten.len() >= 12 && &daten[0..4] == b"RIFF" && &daten[8..12] == b"WAVE"
}

fn zahl16(b: &[u8]) -> u32 {
    u16::from_le_bytes([b[0], b[1]]) as u32
}

fn zahl32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Liest eine WAV-Datei und gibt die Töne zum Abspielen zurück.
pub(super) fn entpacken(daten: &[u8]) -> Result<Vec<i16>, String> {
    let kaputt = || "Des WAV is kaputt: Es hört mittn drin auf.".to_string();
    // Die Datei besteht aus Abschnitten: vier Zeichen Name, vier Bytes Länge, dann der Inhalt.
    let (mut art, mut daten_teil): (Option<(u32, usize, u32, usize)>, Option<&[u8]>) = (None, None);
    let mut stelle = 12;
    while stelle + 8 <= daten.len() {
        let name = &daten[stelle..stelle + 4];
        let laenge = zahl32(&daten[stelle + 4..stelle + 8]) as usize;
        let inhalt = stelle + 8;
        if name == b"fmt " {
            let f = daten.get(inhalt..inhalt + 16).ok_or_else(kaputt)?;
            let mut kennung = zahl16(&f[0..2]);
            // "Erweitert": Was wirklich drin ist, steht weiter hinten.
            if kennung == 0xFFFE {
                kennung = zahl16(daten.get(inhalt + 24..inhalt + 26).ok_or_else(kaputt)?);
            }
            art = Some((kennung, zahl16(&f[2..4]) as usize, zahl32(&f[4..8]), zahl16(&f[14..16]) as usize));
        } else if name == b"data" {
            // Manche Programme schreiben die Länge nicht fertig: Dann gilt der Rest der Datei.
            let ende = inhalt.saturating_add(laenge).min(daten.len());
            daten_teil = Some(&daten[inhalt.min(daten.len())..ende]);
            break;
        }
        // Abschnitte fangen an geraden Stellen an.
        stelle = inhalt.saturating_add(laenge).saturating_add(laenge & 1);
    }
    let (Some((kennung, kanaele, rate, bits)), Some(roh)) = (art, daten_teil) else {
        return Err("Des is ka WAV, des i lesn kaun: Do fehlt de Beschreibung oda de Tön söwa.".to_string());
    };
    if kanaele == 0 || !(1000..=768_000).contains(&rate) {
        return Err(format!("Des WAV hot {kanaele} Kanäle und {rate} Werte in da Sekundn: Des kaun i ned spün."));
    }
    let bytes = bits / 8;
    let lesen: fn(&[u8]) -> i16 = match (kennung, bits) {
        (1, 8) => |b| ((b[0] as i16) - 128) << 8,
        (1, 16) => |b| i16::from_le_bytes([b[0], b[1]]),
        (1, 24) => |b| i16::from_le_bytes([b[1], b[2]]),
        (1, 32) => |b| i16::from_le_bytes([b[2], b[3]]),
        (3, 32) => |b| (f32::from_le_bytes([b[0], b[1], b[2], b[3]]).clamp(-1.0, 1.0) * 32767.0) as i16,
        (3, 64) => |b| (f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]).clamp(-1.0, 1.0) * 32767.0) as i16,
        _ => {
            return Err(format!(
                "Des WAV is so pockt, wia i's ned lesn kaun (Oat {kennung}, {bits} Bit). Es gehn ungepockte Tön mit 8, 16, 24 oda 32 Bit."
            ));
        }
    };
    // Von mehr als zwei Kanälen zählen die ersten zwei.
    let nehmen = kanaele.min(2);
    let schritt = kanaele * bytes;
    let mut werte: Vec<i16> = Vec::with_capacity(roh.len() / schritt * nehmen);
    for stueck in roh.chunks_exact(schritt) {
        for kanal in 0..nehmen {
            werte.push(lesen(&stueck[kanal * bytes..]));
        }
    }
    if werte.is_empty() {
        return Err("In dem WAV san kane Tön drin.".to_string());
    }
    // Umrechnen auf zwei Kanäle und 44100 Werte pro Sekunde macht dieselbe Funktion wie bei MP3
    // (vorne und hinten ist hier nichts wegzuschneiden).
    let kopf = Kopf {
        anfang: 0,
        rate,
        kanaele: nehmen as u16,
        bitrate: 0,
        stueck_bytes: 0,
        werte_pro_stueck: 0,
        vorlauf: Some(0),
        nachlauf: 0,
        stuecke: None,
    };
    Ok(zuschneiden(&werte, &kopf, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eine WAV-Datei mit diesen Tönen (ganze Zahlen mit 16 Bit).
    fn wav(kanaele: u16, rate: u32, werte: &[i16]) -> Vec<u8> {
        let mut d = Vec::new();
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&(36 + werte.len() as u32 * 2).to_le_bytes());
        d.extend_from_slice(b"WAVEfmt ");
        d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&kanaele.to_le_bytes());
        d.extend_from_slice(&rate.to_le_bytes());
        d.extend_from_slice(&(rate * kanaele as u32 * 2).to_le_bytes());
        d.extend_from_slice(&(kanaele * 2).to_le_bytes());
        d.extend_from_slice(&16u16.to_le_bytes());
        d.extend_from_slice(b"data");
        d.extend_from_slice(&(werte.len() as u32 * 2).to_le_bytes());
        for w in werte {
            d.extend_from_slice(&w.to_le_bytes());
        }
        d
    }

    #[test]
    fn liest_wav_dateien() {
        // Zwei Kanäle, schon mit 44100: kommt genau so heraus.
        let stereo = wav(2, 44100, &[1, -1, 2, -2, 3, -3]);
        assert!(ist_wav(&stereo) && !ist_wav(b"ID3 und so weida"));
        assert_eq!(entpacken(&stereo).unwrap(), vec![1, -1, 2, -2, 3, -3]);
        // Ein Kanal: derselbe Ton links und rechts.
        assert_eq!(entpacken(&wav(1, 44100, &[5, -7])).unwrap(), vec![5, 5, -7, -7]);
        // Halbe Rate: doppelt so viele Werte, dazwischen geradlinig.
        assert_eq!(entpacken(&wav(1, 22050, &[0, 100, 200])).unwrap(), vec![0, 0, 50, 50, 100, 100, 150, 150, 200, 200, 200, 200]);
        // 8 Bit (ohne Vorzeichen, 128 ist Stille) und Kommazahlen.
        let mut acht = wav(1, 44100, &[]);
        acht[34] = 8;
        acht.extend_from_slice(&[128, 255, 0]);
        acht[40] = 3;
        assert_eq!(entpacken(&acht).unwrap(), vec![0, 0, 32512, 32512, -32768, -32768]);
        let mut komma = wav(1, 44100, &[]);
        komma[20] = 3;
        komma[34] = 32;
        for w in [0.0f32, 0.5, -1.0, 7.0] {
            komma.extend_from_slice(&w.to_le_bytes());
        }
        komma[40] = 16;
        assert_eq!(entpacken(&komma).unwrap(), vec![0, 0, 16383, 16383, -32767, -32767, 32767, 32767]);
        // Ein Abschnitt, den wir nicht kennen, vor den Tönen: wird übersprungen.
        let mut mit_liste = stereo[..36].to_vec();
        mit_liste.extend_from_slice(b"LIST\x03\x00\x00\x00abc\x00");
        mit_liste.extend_from_slice(&stereo[36..]);
        assert_eq!(entpacken(&mit_liste).unwrap(), vec![1, -1, 2, -2, 3, -3]);
    }

    #[test]
    fn sagt_was_nicht_geht() {
        assert!(entpacken(b"RIFF\x04\x00\x00\x00WAVE").unwrap_err().starts_with("Des is ka WAV, des i lesn kaun"));
        let mut gepackt = wav(2, 44100, &[1, 2]);
        gepackt[20] = 85; // MP3 in einer WAV-Hülle
        assert!(entpacken(&gepackt).unwrap_err().starts_with("Des WAV is so pockt, wia i's ned lesn kaun (Oat 85, 16 Bit)"));
        assert_eq!(entpacken(&wav(2, 44100, &[])).unwrap_err(), "In dem WAV san kane Tön drin.");
    }
}
