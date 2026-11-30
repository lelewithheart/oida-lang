// Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.

using System;
using System.Collections.Generic;

var wiaOft = new Dictionary<long, long>();
for (long i = 0; i < 3000000; i++)
{
    long k = (i * i + 7 * i) % 150001;
    wiaOft.TryGetValue(k, out long bisher);
    wiaOft[k] = bisher + 1;
}
long pruef = 0;
for (long k = 0; k <= 150000; k++)
{
    wiaOft.TryGetValue(k, out long n);
    pruef += n * (k % 1000);
}
Console.WriteLine(wiaOft.Count + " " + pruef);
