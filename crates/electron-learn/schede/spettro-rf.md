# Analisi spettrale a radiofrequenza

L'analizzatore di spettro mostra la **potenza in funzione della frequenza**. A radiofrequenza è lo strumento più usato: dice se un trasmettitore emette solo dove deve, se un ricevitore viene disturbato e da che cosa.

## dBm e dBc

- **dBm**: potenza riferita a 1 mW. 0 dBm = 1 mW, −30 dBm = 1 µW, −90 dBm = 1 pW. Un chip BLE trasmette tra −20 e +8 dBm e riceve segnali fino a circa −97 dBm.
- **dBc**: dB rispetto alla portante (il segnale più forte). "Armonica a −40 dBc" vuol dire 40 dB sotto il segnale utile.

## Il rumore di fondo

Anche senza segnale lo schermo non è vuoto: c'è il **rumore termico**, che vale

N = −174 dBm/Hz + 10·log10(RBW) + NF + G

- −174 dBm/Hz è kT a temperatura ambiente;
- **RBW** è la banda di risoluzione dell'analizzatore: con RBW 10 volte più stretta il rumore scende di 10 dB, le righe pure no;
- **NF** e **G** sono la cifra di rumore e il guadagno della catena.

Un canale BLE è largo circa 1 MHz: il rumore in quella banda è −114 dBm più la NF del ricevitore. Il segnale deve stare una decina di dB sopra per essere decodificato.

## Le non linearità

Un amplificatore vero non è perfettamente lineare. Si descrive con un polinomio

y = a1·x + a2·x² + a3·x³

Con due toni f1 e f2 in ingresso, all'uscita compaiono:

| Ordine | Prodotti | Dove cadono |
|---|---|---|
| 1 | f1, f2 | i segnali amplificati |
| 2 | 2f1, 2f2, f1+f2, f2−f1 | lontano, facili da filtrare |
| 3 | 3f1, 3f2 | lontano |
| 3 | **2f1−f2, 2f2−f1** | **vicinissimi ai segnali**: non si filtrano |

I prodotti **2f1−f2** e **2f2−f1** sono il problema principale dei ricevitori: due segnali forti fuori dal canale ne creano uno finto dentro il canale.

## IIP3 e la regola del 3:1

Per ogni dB in più all'ingresso, i segnali crescono di 1 dB e i prodotti del terzo ordine di **3 dB**. Le due rette si incontrerebbero nel **punto d'intercetta del terzo ordine**, IP3 (riferito all'ingresso: IIP3; all'uscita: OIP3 = IIP3 + G).

Dal grafico si misura così:

OIP3 = P_out + ΔdBc / 2

dove ΔdBc è la distanza tra un tono e il suo prodotto 2f1−f2. Il punto di compressione a 1 dB è circa 10 dB sotto l'IIP3.

## Il mixer e la frequenza immagine

Un mixer moltiplica il segnale per l'oscillatore locale (LO): escono f_RF − f_LO (la **IF**) e f_RF + f_LO. Ma alla stessa IF arriva anche un segnale a

f_immagine = 2·f_LO − f_RF

dall'altra parte dell'LO. È la **frequenza immagine**: va tolta **prima** del mixer con un filtro, perché dopo è indistinguibile dal segnale buono. Nello scenario "Supereterodina" i due toni a 2440 e 2360 MHz escono entrambi a 40 MHz.

I chip BLE moderni (come i Nordic) usano una IF bassa o zero, con mixer in quadratura (I/Q) che cancellano l'immagine senza filtri.

## BLE e Wi-Fi

La banda a 2,4 GHz è condivisa:

- **BLE**: 40 canali da 2 MHz, da 2402 a 2480 MHz. I canali **37, 38 e 39** (2402, 2426, 2480 MHz) sono quelli di **advertising**, scelti negli spazi tra i canali Wi-Fi 1, 6 e 11;
- **Wi-Fi**: canali larghi 20–22 MHz; in Europa si usano di solito 1, 6 e 11 (2412, 2437, 2462 MHz).

Lo scenario "Due Wi-Fi forti" mostra come due segnali Wi-Fi a 2437 e 2448 MHz producano un prodotto 2f1−f2 esattamente a **2426 MHz**, sul canale di advertising 38, più forte di un segnale BLE debole.

Per l'**AoA** (angolo d'arrivo) conta anche questo: un disturbo che entra in modo diverso nelle antenne dell'array falsa la fase misurata, e quindi l'angolo.

## Che cosa non è simulato

- La modulazione: i segnali sono toni puri. Un segnale BLE (GFSK) o Wi-Fi (OFDM) occupa una banda, e i suoi prodotti d'intermodulazione sono ancora più larghi.
- Il rumore di fase dell'oscillatore locale e le spurie dei sintetizzatori.
- La compressione forte: il modello vale qualche dB sotto il P1dB.
