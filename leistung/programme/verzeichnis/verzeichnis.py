# Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.

wia_oft = {}
for i in range(3000000):
    k = (i * i + 7 * i) % 150001
    wia_oft[k] = wia_oft.get(k, 0) + 1
pruef = 0
for k in range(150001):
    pruef += wia_oft.get(k, 0) * (k % 1000)
print(len(wia_oft), pruef)
