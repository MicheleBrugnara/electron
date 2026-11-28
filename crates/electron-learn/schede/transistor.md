# Transistor bipolare (BJT)

Il transistor bipolare ha tre terminali: **collettore**, **base** ed **emettitore**. Una piccola corrente di base controlla una corrente di collettore molto più grande.

Ic = β · Ib

Il guadagno β (hFE nei datasheet) varia molto da esemplare a esemplare, anche da 100 a 400 per lo stesso modello: un buon circuito non deve dipendere dal suo valore esatto.

## Le tre zone di funzionamento

| Zona | Condizione (NPN) | Uso |
| --- | --- | --- |
| Interdizione | Vbe < 0,5 V circa | interruttore aperto |
| Zona attiva | Vbe ≈ 0,65 V e Vce > 0,3 V | amplificatore |
| Saturazione | Vce ≈ 0,1–0,2 V | interruttore chiuso |

Nel PNP tutte le tensioni e le correnti hanno il segno opposto: l'emettitore va verso il positivo.

## Come interruttore

Per saturarlo con certezza si fornisce una corrente di base 5–10 volte superiore a quella minima: Ib > Ic / β. Esempio: per accendere un LED da 20 mA con un BC547 bastano 0,2 mA teorici; con 5 V e Vbe ≈ 0,7 V si sceglie RB ≈ (5 − 0,7) / 1 mA ≈ 4,7 kΩ.

## Come amplificatore (emettitore comune)

Si polarizza la base con un partitore e si mette una resistenza sull'emettitore, così il punto di lavoro dipende poco da β. Il guadagno di tensione è circa

Av ≈ −RC / RE

Con un condensatore in parallelo a RE il guadagno sale molto, ma diventa meno stabile.

## Come lo simula ElectrON

Con il modello di Ebers-Moll: due giunzioni esponenziali come quelle del diodo, più l'**effetto Early**, per cui la corrente di collettore cresce un po' con Vce. Passa con il mouse sul transistor per leggere la zona di funzionamento, Vbe, Vce, Ic, Ib e il rapporto Ic/Ib.

## Da provare in ElectrON

Apri l'esempio "LED comandato da un transistor" e aumenta la resistenza di base fino a 470 kΩ: il transistor esce dalla saturazione e il LED si affievolisce.
