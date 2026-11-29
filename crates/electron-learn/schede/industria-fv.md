# Impianti industriali e fotovoltaici

## Dal progetto tipo al progetto vero

Un impianto industriale si progetta a pezzi, ognuno con la sua norma: il **generatore fotovoltaico** (guida CEI 82-25, CEI EN 62548), la **connessione alla rete** (CEI 0-21 in bassa tensione, CEI 0-16 in media), la **cabina di trasformazione** (CEI EN 61936-1, CEI EN 50522), le **partenze motore** (CEI EN 60947-4-1, CEI EN 60204-1) e i **quadri** (CEI EN 61439). Sopra tutto c'è la CEI 64-8, che vale per ogni linea in bassa tensione.

I progetti tipo dell'area mettono insieme questi pezzi e fanno tutte le verifiche: si parte da uno di loro, si cambiano i dati e si guarda che cosa smette di passare. La relazione tecnica in PDF raccoglie dati, verifiche con l'esito, apparecchi da prevedere e gli schemi del quadro.

## La stringa fotovoltaica e la temperatura

Un modulo al silicio perde circa lo 0,3 % di tensione per ogni grado in più. Le due condizioni estreme sono:

- **l'alba d'inverno**: cella fredda come l'aria (−10 °C al nord) e circuito aperto, perché l'inverter non è ancora partito. La tensione a vuoto della stringa è la più alta dell'anno e non deve superare **la tensione massima dell'inverter** né quella di sistema del modulo (1000 o 1500 V): oltre, l'inverter si rompe;
- **il mezzogiorno d'agosto**: la cella arriva a 60–70 °C (Tc = Ta + (NOCT − 20)·G/800). La tensione di massima potenza è la più bassa e deve restare **sopra il minimo della finestra MPPT**, altrimenti l'inverter perde produzione proprio quando c'è più sole.

Il numero di moduli in serie sta quindi tra due limiti che dipendono dal sito: per questo la stessa stringa che va bene a Palermo può essere troppo lunga a Bolzano.

## Stringhe in parallelo e fusibili

Le stringhe sullo stesso inseguitore si sommano in corrente. Se una stringa va in corto, le altre le mandano dentro la loro corrente al contrario. Con una o due stringhe la corrente inversa resta sotto quella che il modulo regge; **da tre stringhe in su** servono i fusibili gPV su entrambi i poli, con 1,5 Isc ≤ In ≤ 2,4 Isc (CEI EN 62548).

| Grandezza | Regola |
|---|---|
| Cavo di stringa | H1Z2Z2-K, portata ≥ 1,25 Isc |
| Caduta lato c.c. | ≤ 2 %, meglio ≤ 1 % |
| Rapporto c.c./c.a. | tra 0,9 e 1,3 |
| Scaricatori lato c.c. | tipo 2, Ucpv ≥ tensione a vuoto massima |

## La connessione: CEI 0-21

Un impianto che immette in rete è un **utente attivo**. In bassa tensione la CEI 0-21 chiede:

- connessione **monofase solo fino a 6 kW**;
- la **protezione di interfaccia (SPI)**, che stacca l'impianto se tensione o frequenza escono dalla finestra ammessa (per esempio 59.S2 a 264,5 V in 0,2 s, 81<.S2 a 47,5 Hz), così l'impianto non resta in isola durante un guasto della rete. Fino a **11,08 kW** può essere integrata nell'inverter, oltre è un relè esterno che comanda il **dispositivo di interfaccia (DDI)**;
- oltre **20 kW** un **rincalzo**: un secondo dispositivo che apre se il DDI non apre;
- oltre 100 kW, di norma, la connessione passa in media tensione con la CEI 0-16.

L'innalzamento di tensione sulla linea c.a. va tenuto entro l'1 %: l'inverter alza la tensione per immettere, e con un cavo lungo arriva alla soglia 59.S1 (253 V di media su 10 minuti) e si stacca nelle ore migliori.

## La cabina MT/BT

Sopra qualche centinaio di kW conviene comprare l'energia in media tensione (15 o 20 kV) e trasformarla in cabina. Il progetto parte dal carico:

1. **potenza contemporanea** = installata × contemporaneità × (1 + riserva), divisa per il cos φ dopo il rifasamento: si sceglie il trasformatore unificato che la regge (100, 160, 250, 400, 630, 800, 1000 kVA…);
2. **corto sulle sbarre BT** con il metodo della IEC 60909: rete del distributore riportata in BT più l'impedenza del trasformatore (ucc 4 % fino a 630 kVA, 6 % oltre). Un 630 kVA dà circa 24 kA: l'interruttore generale BT deve avere Icu almeno così e un potere di chiusura sul picco ip = κ·√2·Ik;
3. **protezione generale (PG)** sul lato MT, con le soglie del distributore: tipicamente I>> 250 A in 0,5 s e I>>> 600 A in 0,12 s. All'accensione il trasformatore assorbe una corrente di magnetizzazione di 10–12 In che si smorza in pochi decimi di secondo: non deve far scattare la PG;
4. **selettività**: un corto sulle sbarre BT, visto dal lato MT, vale Ik·400/Un. Finché resta sotto la soglia istantanea, apre l'interruttore BT e la cabina resta in servizio. Con trasformatori grandi (1250 kVA e oltre) questa selettività si perde;
5. **terra**: la tensione totale di terra UE = RE·IE deve restare sotto la tensione di contatto ammissibile UTp della CEI EN 50522, che dipende dal tempo di eliminazione del guasto (80 V oltre 10 s, 117 V a 1 s, 220 V a 0,5 s).

Le perdite del trasformatore sono a vuoto P0 (sempre, tutto l'anno) e nel rame Pk·x² (con il carico). Il rendimento è massimo quando le due si uguagliano, di solito tra il 40 e il 60 % del carico.

## Il rifasamento

Il distributore fa pagare l'energia reattiva quando il cos φ medio scende sotto 0,95. Si rifasa con condensatori: Qc = P·(tan φ1 − tan φ2). In cabina si mette un **condensatore fisso** per la magnetizzazione del trasformatore (circa il 2 % di Sn) e una **batteria automatica** a gradini per i carichi. Con molti inverter e azionamenti le armoniche risuonano con i condensatori: servono batterie con **reattanze di blocco**.

## La partenza motore

Un motore asincrono a gabbia all'avviamento assorbe 6–8 volte la corrente nominale per qualche secondo. Gli avviamenti si scelgono in base al carico e alla rete:

| Avviamento | Corrente di spunto | Coppia di spunto | Quando |
|---|---|---|---|
| Diretto | 6–8 In | piena (≈ 2 Cn) | motori piccoli, rete robusta |
| Stella-triangolo | un terzo | un terzo | pompe e ventilatori, avviamento a vuoto |
| Avviatore statico | limitata (3–4 In) | col quadrato della corrente | pompe, colpo d'ariete, nastri leggeri |
| Inverter | ≈ In | piena, a ogni velocità | regolazione e risparmio energetico |

Con una pompa o un ventilatore la potenza cresce col cubo della velocità: all'80 % della portata con l'inverter si consuma circa metà della potenza, invece di strozzare il flusso con una valvola.

Le protezioni della partenza sono un **salvamotore** (o interruttore solo magnetico più relè termico), il **contattore** scelto in categoria **AC-3** e il **coordinamento di tipo 2** (CEI EN 60947-4-1): dopo un corto il contattore può essere saldato leggermente ma si riusa. Nello stella-triangolo il relè termico sta sui rami del triangolo e si regola a In/√3.

La linea deve reggere la regolazione del termico, perdere al massimo il 4 % in marcia e circa il 15 % allo spunto (la coppia cala col quadrato della tensione), e il corto in fondo deve far scattare il magnetico. I condensatori a bordo motore non devono superare il 90 % della reattiva a vuoto, per evitare l'autoeccitazione, e **non si mettono mai** ai morsetti di un inverter o di un avviatore statico.

## Quadri: CEI EN 61439

Il quadro è un prodotto: il costruttore fa la **verifica di progetto** (sovratemperatura, tenuta al corto Icw, distanze, grado di protezione) e le **verifiche individuali**, e ne dichiara la conformità con la targa. Il fattore di contemporaneità nominale (RDF) del quadro scende con il numero di circuiti: 0,9 fino a 3, 0,8 con 4–5, 0,7 da 6 a 9, 0,6 oltre.
