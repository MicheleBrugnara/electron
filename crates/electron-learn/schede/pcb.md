# Dalla simulazione al PCB

Quando il circuito funziona nel simulatore, ElectrON ti aiuta a costruirlo davvero in due modi:
con la **distinta materiali** per comprare i pezzi e con la **netlist per KiCad** per disegnare il circuito stampato.

## La distinta materiali (BOM)

Il pulsante **Distinta** salva un file CSV con una riga per ogni tipo di componente:

- **Quantità** e **Riferimenti**: per esempio "3" e "R1, R4, R7";
- **Valore**: 4.7k, 100nF, BC547B…;
- **Descrizione**, presa dal catalogo;
- **Footprint KiCad**: il contenitore previsto, per esempio TO-92 o DIP-8;
- **Note**: avvisi come la polarità degli elettrolitici.

Il separatore è il punto e virgola, così il file si apre direttamente in Excel e LibreOffice in italiano.
Generatori, massa e strumenti non compaiono: non sono componenti da comprare. I generatori diventano un connettore a due pin (l'ingresso dell'alimentazione o del segnale).

Prima di ordinare, controlla che ogni parte esista nella versione che ti serve:

- per le resistenze, la potenza (1/4 W va bene per quasi tutto il segnale);
- per i condensatori, la **tensione di lavoro**, almeno 1,5–2 volte quella che vedono nel circuito;
- per gli elettrolitici, anche la temperatura e la corrente di ripple.

## La netlist per KiCad

KiCad è un programma gratuito e open source per schemi e circuiti stampati (kicad.org).
Il pulsante **KiCad** salva un file `.net` con:

- ogni componente, con il suo riferimento, il valore e il **footprint**;
- ogni collegamento (net), con i **numeri dei pin** reali del contenitore.

Per usarla:

1. In KiCad crea un nuovo progetto e apri l'**editor PCB**.
2. Menu **File → Importa → Netlist…**, scegli il file `.net` e premi **Carica e chiudi**.
3. I componenti compaiono ammucchiati, collegati dalle linee sottili della **ratsnest**:
   disponili sulla scheda e traccia le piste.
4. Lancia il **controllo delle regole (DRC)** prima di mandare la scheda in produzione.

## Footprint: controllali sempre

ElectrON sceglie un contenitore tipico per ogni parte (TO-92 per il BC547, DIP-8 per l'LM358,
SOT-23 per l'AO3400, resistenze assiali a passo 10 mm…). Il tuo pezzo potrebbe essere diverso:
un 2N7000 esiste anche in SOT-23, un condensatore può avere un altro passo.

- Confronta sempre il footprint con il **datasheet del pezzo che compri**.
- In KiCad puoi cambiare il footprint con **Modifica → Cambia footprint** sul componente.
- Se KiCad dice che non trova un footprint, la libreria ha un nome diverso: assegnalo a mano.

La numerazione dei pin, invece, segue i datasheet: il catodo del diodo è il pin 1 (la fascia),
nel BC547 l'ordine è C-B-E, nei 2N2222A e 2N3904 è E-B-C, nel TO-220 dei MOSFET è G-D-S.

## Cosa aggiunge l'esportazione

Nel simulatore alcuni pin sono impliciti; sul PCB vanno collegati davvero:

- l'**alimentazione delle porte logiche e degli op-amp** (VCC e GND, V+ e V−): finisce sulle net
  `+5V`, `+3V3`, `V+`, `V-` o `VCC`. Se un generatore DC con il negativo a massa fornisce quella
  tensione, la net prende lo stesso nome e si collega da sola;
- il **reset del 555** (pin 4) va all'alimentazione; il pin CTRL (5) resta libero, ma un
  condensatore da 10 nF verso massa lo rende più stabile;
- gli **ingressi CLR e PRE** del 74HC74 vanno a VCC, così il flip-flop non si azzera da solo.

Due regole d'oro che il simulatore non controlla:

- ogni circuito integrato vuole un **condensatore di disaccoppiamento da 100 nF** tra
  alimentazione e massa, vicinissimo ai suoi pin;
- gli **ingressi delle porte non usate** (le altre porte dello stesso 74HC) non vanno lasciati
  aperti: collegali a massa o a VCC.
