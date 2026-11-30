// Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.

use std::collections::HashMap;

fn main() {
    let mut wia_oft: HashMap<i64, i64> = HashMap::new();
    for i in 0..3_000_000i64 {
        let k = (i * i + 7 * i) % 150001;
        *wia_oft.entry(k).or_insert(0) += 1;
    }
    let mut pruef: i64 = 0;
    for k in 0..=150000i64 {
        pruef += wia_oft.get(&k).copied().unwrap_or(0) * (k % 1000);
    }
    println!("{} {}", wia_oft.len(), pruef);
}
