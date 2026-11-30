// Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.

const wiaOft = new Map();
for (let i = 0; i < 3000000; i++) {
    const k = (i * i + 7 * i) % 150001;
    wiaOft.set(k, (wiaOft.get(k) ?? 0) + 1);
}
let pruef = 0;
for (let k = 0; k <= 150000; k++) {
    pruef += (wiaOft.get(k) ?? 0) * (k % 1000);
}
console.log(wiaOft.size + " " + pruef);
