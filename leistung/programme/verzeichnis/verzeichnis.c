// Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.
//
// C hat kein Verzeichnis: Hier steht das Übliche, eine eigene Tabelle mit offener Adressierung.

#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>

typedef struct {
    int64_t *schluessel;
    int64_t *werte;
    char *belegt;
    size_t platz;
    size_t anzahl;
} Tabelle;

static size_t streuen(int64_t k) {
    uint64_t x = (uint64_t)k * 0x9E3779B97F4A7C15ull;
    return (size_t)(x ^ (x >> 32));
}

static void anlegen(Tabelle *t, size_t platz) {
    t->schluessel = malloc(platz * sizeof(int64_t));
    t->werte = malloc(platz * sizeof(int64_t));
    t->belegt = calloc(platz, 1);
    t->platz = platz;
    t->anzahl = 0;
}

static int64_t *stelle(Tabelle *t, int64_t k, int anlegen_wenn_fehlt);

static void wachsen(Tabelle *t) {
    Tabelle neu;
    anlegen(&neu, t->platz * 2);
    for (size_t i = 0; i < t->platz; i++) {
        if (t->belegt[i]) {
            *stelle(&neu, t->schluessel[i], 1) = t->werte[i];
        }
    }
    free(t->schluessel);
    free(t->werte);
    free(t->belegt);
    *t = neu;
}

static int64_t *stelle(Tabelle *t, int64_t k, int anlegen_wenn_fehlt) {
    if (anlegen_wenn_fehlt && (t->anzahl + 1) * 4 > t->platz * 3) {
        wachsen(t);
    }
    size_t i = streuen(k) & (t->platz - 1);
    while (t->belegt[i]) {
        if (t->schluessel[i] == k) {
            return &t->werte[i];
        }
        i = (i + 1) & (t->platz - 1);
    }
    if (!anlegen_wenn_fehlt) {
        return NULL;
    }
    t->belegt[i] = 1;
    t->schluessel[i] = k;
    t->werte[i] = 0;
    t->anzahl++;
    return &t->werte[i];
}

int main(void) {
    Tabelle wia_oft;
    anlegen(&wia_oft, 16);
    for (int64_t i = 0; i < 3000000; i++) {
        int64_t k = (i * i + 7 * i) % 150001;
        *stelle(&wia_oft, k, 1) += 1;
    }
    int64_t pruef = 0;
    for (int64_t k = 0; k <= 150000; k++) {
        int64_t *n = stelle(&wia_oft, k, 0);
        pruef += (n ? *n : 0) * (k % 1000);
    }
    printf("%zu %lld\n", wia_oft.anzahl, (long long)pruef);
    return 0;
}
