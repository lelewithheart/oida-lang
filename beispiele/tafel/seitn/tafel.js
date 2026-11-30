// Die Tafel im Browser. Alles, was jemand eintippt, kommt nur als Text in die Seite (textContent),
// nie als HTML. Was gilt, sagt der Wirt: Nach jeder Änderung schickt er über den Sockn /live alle
// Karten, und die Seite zeichnet sie neu.
"use strict";

const FOABN = ["#ffd166", "#ef8a62", "#9ad0a0", "#7fb2e5", "#c39bd3", "#bdb6a6"];
const el = id => document.getElementById(id);

let kortn = [];            // was der Wirt zuletzt geschickt hat
let zug = null;            // was gerade gezogen wird (siehe "ziehen" unten)
let offen = null;          // die Karte im Formular (null: eine neue)
let neich_in = "zum_tuan"; // für eine neue Karte: in welche Spalte

// ------------------------------------------------------------- mit dem Wirt reden

async function frog(oat, weg, daten) {
  const antwort = await fetch(weg, {
    method: oat,
    headers: daten ? { "content-type": "application/json" } : {},
    body: daten ? JSON.stringify(daten) : undefined,
  });
  if (!antwort.ok) {
    let meldung = "Da Wirt sogt " + antwort.status;
    try { meldung = (await antwort.json()).meldung || meldung; } catch (_) {}
    throw new Error(meldung);
  }
  return antwort.status == 204 ? null : antwort.json();
}

function staund(text, oat) {
  const s = el("staund");
  s.textContent = text;
  s.className = "staund " + (oat || "");
}

function vabindn() {
  const sockn = new WebSocket((location.protocol == "https:" ? "wss://" : "ws://") + location.host + "/live");
  sockn.onopen = () => staund("live", "do");
  sockn.onmessage = e => { kortn = JSON.parse(e.data); zeichnen(); };
  sockn.onclose = () => {
    staund("ka Vabindung, probier's glei wieda ...", "weg");
    setTimeout(vabindn, 2000);
  };
}

// ------------------------------------------------------------- zeichnen

function zeichnen() {
  if (zug?.laft) return; // nicht mitten im Ziehen; nach dem Loslassen kommt die Tafel ohnehin neu
  const fokus = document.activeElement?.dataset?.nr; // wer mit der Tastatur schiebt, bleibt auf seiner Karte
  for (const spoitn of document.querySelectorAll(".spoitn")) {
    const name = spoitn.dataset.spoitn;
    const liste = spoitn.querySelector(".kortn");
    const drin = kortn.filter(k => k.spoitn == name).sort((a, b) => a.stelle - b.stelle);
    liste.replaceChildren(...drin.map(kortn_element));
    spoitn.querySelector(".zoi").textContent = drin.length;
  }
  if (fokus) document.querySelector(`.kortn [data-nr="${fokus}"]`)?.focus();
}

function kortn_element(k) {
  const li = el("kortn_vorlage").content.firstElementChild.cloneNode(true);
  li.dataset.nr = k.nr;
  li.style.setProperty("--foab", k.farb);
  li.querySelector(".titel").textContent = k.titel;
  li.querySelector(".text").textContent = k.text;
  li.addEventListener("pointerdown", e => zug_aunfaunga(e, k, li));
  li.addEventListener("keydown", e => {
    if (e.key == "Enter") aufmochn(k);
    // Mit Alt und den Pfeilen geht das Verschieben auch ohne Maus.
    if (e.altKey && ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) {
      e.preventDefault();
      mit_tostn(k, e.key);
    }
  });
  return li;
}

// ------------------------------------------------------------- ziehen
//
// Mit Pointer-Events statt HTML-Drag-and-Drop: So geht es mit Maus, Stift und Finger gleich.
// Mit der Maus beginnt das Ziehen, sobald sie sich ein paar Pixel bewegt; mit dem Finger nach
// kurzem Festhalten, damit man über die Karten hinweg noch scrollen kann. Ein Klick ohne
// Ziehen macht die Karte auf.

function zug_aunfaunga(e, k, li) {
  if (e.button != 0 || zug) return;
  zug = { k, li, x: e.clientX, y: e.clientY, id: e.pointerId, laft: false, finga: e.pointerType == "touch" };
  if (zug.finga) {
    zug.uhr = setTimeout(() => zug && zug_los(), 350);
  }
  addEventListener("pointermove", zug_beweg);
  addEventListener("pointerup", zug_aus);
  addEventListener("pointercancel", zug_obbrechn);
}

function zug_los() {
  const r = zug.li.getBoundingClientRect();
  zug.dx = zug.x - r.left;
  zug.dy = zug.y - r.top;
  zug.bild = zug.li.cloneNode(true);
  zug.bild.classList.add("schwebt");
  zug.bild.style.width = r.width + "px";
  document.body.append(zug.bild);
  zug.platz = Object.assign(document.createElement("li"), { className: "platzhoita" });
  zug.platz.style.height = r.height + "px";
  zug.li.after(zug.platz);
  zug.li.classList.add("ziagt");
  zug.laft = true;
  document.body.classList.add("beim_ziagn");
  zug_hin(zug.x, zug.y);
}

function zug_beweg(e) {
  if (!zug || e.pointerId != zug.id) return;
  if (!zug.laft) {
    const weit = Math.hypot(e.clientX - zug.x, e.clientY - zug.y);
    if (zug.finga) {
      if (weit > 10) zug_obbrechn(); // der Finger will scrollen
      return;
    }
    if (weit < 5) return;
    zug_los();
  }
  zug_hin(e.clientX, e.clientY);
}

// Wohin es gerade zeigt: Spalte und Stelle, und der Platzhalter kommt dorthin.
function zug_hin(x, y) {
  zug.bild.style.left = (x - zug.dx) + "px";
  zug.bild.style.top = (y - zug.dy) + "px";
  const spoitn = document.elementFromPoint(x, y)?.closest(".spoitn");
  if (!spoitn) return;
  const liste = spoitn.querySelector(".kortn");
  const andere = [...liste.querySelectorAll(".kortn_eine:not(.ziagt)")];
  const i = andere.findIndex(li => {
    const r = li.getBoundingClientRect();
    return y < r.top + r.height / 2;
  });
  zug.ziel = { spoitn: spoitn.dataset.spoitn, stelle: i < 0 ? andere.length : i };
  liste.insertBefore(zug.platz, andere[zug.ziel.stelle] || null);
}

function zug_aus(e) {
  if (!zug || e.pointerId != zug.id) return;
  const { k, laft, ziel } = zug;
  zug_aufraeumen();
  if (!laft) {
    aufmochn(k);
  } else if (ziel && (ziel.spoitn != k.spoitn || ziel.stelle != k.stelle)) {
    vaschiabn(k, ziel.spoitn, ziel.stelle);
  } else {
    zeichnen();
  }
}

function zug_obbrechn() {
  if (!zug) return;
  const laft = zug.laft;
  zug_aufraeumen();
  if (laft) zeichnen();
}

function zug_aufraeumen() {
  clearTimeout(zug.uhr);
  removeEventListener("pointermove", zug_beweg);
  removeEventListener("pointerup", zug_aus);
  removeEventListener("pointercancel", zug_obbrechn);
  zug.li.classList.remove("ziagt");
  zug.bild?.remove();
  zug.platz?.remove();
  document.body.classList.remove("beim_ziagn");
  zug = null;
}

// Hat der Finger eine Karte gepackt, scrollt die Seite nicht mit.
document.addEventListener("touchmove", e => { if (zug?.laft) e.preventDefault(); }, { passive: false });

// ------------------------------------------------------------- verschieben

function vaschiabn(k, spoitn, stelle) {
  const a = { titel: k.titel, text: k.text, spoitn, stelle, farb: k.farb };
  frog("PUT", "/api/kortn/" + k.nr, a).catch(f => staund(f.message, "weg"));
}

function mit_tostn(k, tostn) {
  const namen = [...document.querySelectorAll(".spoitn")].map(s => s.dataset.spoitn);
  const i = namen.indexOf(k.spoitn);
  if (tostn == "ArrowLeft" && i > 0) vaschiabn(k, namen[i - 1], -1);
  if (tostn == "ArrowRight" && i < namen.length - 1) vaschiabn(k, namen[i + 1], -1);
  if (tostn == "ArrowUp" && k.stelle > 0) vaschiabn(k, k.spoitn, k.stelle - 1);
  if (tostn == "ArrowDown") vaschiabn(k, k.spoitn, k.stelle + 1);
}

for (const spoitn of document.querySelectorAll(".spoitn")) {
  spoitn.querySelector(".neich").addEventListener("click", () => {
    neich_in = spoitn.dataset.spoitn;
    aufmochn(null);
  });
}

// ------------------------------------------------------------- das Formular

const foamular = el("foamular");
const form = foamular.querySelector("form");

for (const [i, foab] of FOABN.entries()) {
  const label = document.createElement("label");
  const knopf = Object.assign(document.createElement("input"), { type: "radio", name: "farb", value: foab });
  knopf.setAttribute("aria-label", "Foab " + (i + 1));
  const punkt = document.createElement("span");
  punkt.style.background = foab;
  label.append(knopf, punkt);
  foamular.querySelector(".foabn").append(label);
}

function aufmochn(k) {
  offen = k;
  el("foamular_titl").textContent = k ? "Kortn ändern" : "Neiche Kortn";
  form.titel.value = k ? k.titel : "";
  form.text.value = k ? k.text : "";
  form.farb.value = k ? k.farb : FOABN[0];
  el("wegwerfn").hidden = !k;
  el("foamular_fehla").hidden = true;
  foamular.showModal();
  form.titel.focus();
}

function fehla(meldung) {
  const p = el("foamular_fehla");
  p.textContent = meldung;
  p.hidden = false;
}

form.addEventListener("submit", async e => {
  e.preventDefault();
  const daten = { titel: form.titel.value, text: form.text.value, farb: form.farb.value };
  try {
    if (offen) {
      await frog("PUT", "/api/kortn/" + offen.nr, { ...daten, spoitn: offen.spoitn, stelle: offen.stelle });
    } else {
      await frog("POST", "/api/kortn", { ...daten, spoitn: neich_in });
    }
    foamular.close();
  } catch (f) {
    fehla(f.message);
  }
});

el("obbrechn").addEventListener("click", () => foamular.close());

el("wegwerfn").addEventListener("click", async () => {
  if (!offen || !confirm("De Kortn '" + offen.titel + "' wirklich wegwerfn?")) return;
  try {
    await frog("DELETE", "/api/kortn/" + offen.nr);
    foamular.close();
  } catch (f) {
    fehla(f.message);
  }
});

vabindn();
