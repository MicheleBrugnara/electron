# Fibra ottica: modi, attenuazione, dispersione, moduli

Una fibra è un filo di vetro (silice) con un **nucleo** a indice di rifrazione un po' più alto del **mantello** che lo circonda. La luce che entra con un angolo abbastanza piccolo resta intrappolata per **riflessione totale** e percorre chilometri perdendo pochissimo. Il mantello è sempre da 125 µm; il nucleo fa la differenza.

## Apertura numerica e modi

- **Apertura numerica** NA = √(n1² − n2²): il seno del semiangolo del cono di luce accettato. Monomodale circa 0,12, multimodale 50 µm 0,20.
- **Frequenza normalizzata** V = 2π·a·NA/λ (a = raggio del nucleo).
- Se **V < 2,405** passa un solo modo: la fibra è **monomodale**. La lunghezza d'onda sopra la quale succede è quella di **taglio** (circa 1260 nm per la G.652).
- Se V è grande passano circa V²/2 modi (indice a gradino) o V²/4 (indice graduale): centinaia in una 50/125 a 850 nm.

| Tipo | Nucleo | Guaina (TIA-598) | Uso |
|---|---|---|---|
| OS2 (G.652.D) | 9 µm | gialla | tutto ciò che è lungo: campus, reti geografiche, FTTH |
| OM1 | 62,5 µm | arancione | impianti vecchi |
| OM2 | 50 µm | arancione | impianti vecchi |
| OM3 | 50 µm, per laser | acqua | data center, dorsali di edificio |
| OM4 | 50 µm, per laser | acqua o viola | data center, 25G e 100G corti |

Nella monomodale la luce non sta tutta nel nucleo: il **diametro del campo modale** (9,2 µm a 1310 nm) è un po' più grande del nucleo.

## Attenuazione e finestre

La perdita dipende dalla lunghezza d'onda:

- **diffusione di Rayleigh**, ∝ 1/λ⁴: le piccole disomogeneità del vetro. Domina sotto 1500 nm;
- **assorbimento infrarosso** della silice: fa risalire la curva sopra 1600 nm;
- **picco dell'acqua** a 1383 nm (ioni OH): eliminato nelle fibre "low water peak" G.652.D.

| Finestra / banda | λ | Fibra nuda | Valore di progetto del cavo |
|---|---|---|---|
| prima finestra | 850 nm | 2,3 dB/km (OM3/OM4) | 3,0 dB/km (TIA-568.3-D) |
| banda O | 1260–1360 nm | 0,32 dB/km (SMF-28 Ultra) | 0,4 dB/km (G.652.D) |
| banda C | 1530–1565 nm | 0,18 dB/km | 0,3 dB/km |

Il rame Cat 6A perde 45 dB in 100 m a 500 MHz; la monomodale perde 0,3 dB in un chilometro.

## Dispersione

Un impulso di luce si allarga strada facendo; quando gli impulsi vicini si toccano i bit si confondono (interferenza tra simboli).

- **Modale** (solo multimodale): i modi fanno percorsi diversi. Il profilo a indice graduale la riduce, perché i raggi più lunghi passano dove il vetro è più "veloce". La fibra la dichiara come **banda modale efficace** EMB: OM3 2000 MHz·km, OM4 4700 MHz·km a 850 nm. È lei a decidere le portate: 10GBASE-SR 300 m su OM3, 400 m su OM4.
- **Cromatica**: ogni colore viaggia a velocità diversa. Allargamento Δt = |D|·L·Δλ. Nella G.652 D(λ) = S0/4·(λ − λ0⁴/λ³), zero attorno a **1310 nm**, circa **17 ps/(nm·km) a 1550 nm**.
- Per un laser stretto conta la banda del segnale: un ricevitore NRZ tollera circa 10⁵/B² ps/nm (B in Gbit/s), cioè 1000 ps/nm a 10G (60 km a 1550) ma solo 150 ps/nm a 25G. Per questo i 25G e i 100G restano a 1310 nm.
- **Di polarizzazione** (PMD): conta solo sopra i 10G e su centinaia di km.

## Sorgenti

| Sorgente | λ | Larghezza | Dove |
|---|---|---|---|
| LED | 850 / 1300 nm | 30–60 nm | vecchie reti a 100 Mbit/s |
| VCSEL | 850 nm | 0,45 nm RMS | moduli SR su multimodale |
| laser Fabry-Pérot | 1310 nm | 1–3 nm | 1000BASE-LX |
| laser DFB / EML | 1310 / 1550 nm | < 0,1 nm | LR, ER, ZR |

I moduli sono in **classe 1** (IEC 60825-1): sicuri, ma non si guarda mai dentro una fibra con un microscopio.

## Moduli SFP

Un modulo **SFP** (1G), **SFP+** (10G), **SFP28** (25G) o **QSFP28** (100G, quattro corsie da 25G) si infila nello switch e contiene laser, fotodiodo ed elettronica. Il datasheet dà:

- potenza trasmessa media, minima e massima (dBm);
- sensibilità del ricevitore (la potenza minima) e il massimo prima della saturazione;
- portata dichiarata per tipo di fibra.

| Standard | λ | Fibra | Portata | Bilancio (Tx min − sensibilità) |
|---|---|---|---|---|
| 1000BASE-SX | 850 | OM2/OM3 | 550 m / 1 km | 7,5 dB |
| 1000BASE-LX | 1310 | OS2 | 10 km | 10,5 dB |
| 1000BASE-ZX | 1550 | OS2 | 70 km | 23 dB |
| 10GBASE-SR | 850 | OM3/OM4 | 300 / 400 m | 2,6 dB |
| 10GBASE-LR | 1310 | OS2 | 10 km | 6,2 dB |
| 10GBASE-ER | 1550 | OS2 | 40 km | 11,1 dB |
| 25GBASE-SR | 850 | OM3/OM4 | 70 / 100 m | 1,9 dB |
| 100GBASE-LR4 | 1310 (4 colori) | OS2 | 10 km | 6,3 dB |

Le varianti **BiDi** (BX) usano una sola fibra con due colori diversi nei due versi: si comprano in coppia, U e D.

## Il bilancio di potenza

Perdite = α·L + n_connessioni · 0,75 dB + n_giunti · 0,3 dB (valori di progetto TIA-568.3-D; tipici 0,3 e 0,05 dB)

Margine = (Tx minimo − sensibilità) − perdite

- monomodale: lascia **3 dB** per riparazioni future e invecchiamento;
- multimodale: le portate IEEE comprendono già le penalità; basta un margine positivo;
- **collegamenti corti con moduli potenti** (ER, ZR): il ricevitore si satura, serve un attenuatore da 5–10 dB.

## In pratica

1. Dentro l'edificio, fino a 100–300 m: multimodale OM4 e moduli SR. Tra edifici e per il futuro: monomodale OS2.
2. Connettori **LC** duplex sui moduli; **MPO** per i moduli paralleli (SR4). Lucidatura **UPC** (blu) o **APC** (verde, angolata 8°, per FTTH e video): non si mescolano.
3. Tx di un capo nell'Rx dell'altro: le fibre si incrociano.
4. Pulisci i connettori, sempre: un granello di polvere vale più di un chilometro di fibra.
5. Misura con un power meter (perdita totale) o un **OTDR**, il "TDR" della luce, che mostra giunti e connettori lungo il percorso.

## Sul campo: cavo, posa e capo remoto

- **Cavo da esterno**: tubetto con gel (*loose tube*) contro l'acqua, guaina PE, filati di vetro **antiroditore**. Il cavo **dielettrico** (senza metallo) non porta tensioni e non va messo a terra: può stare nello stesso tubo di una linea elettrica. L'armato in acciaio serve per l'interramento diretto, ma va a terra e nel tubo dell'energia non ci va.
- **Tubo**: diametro interno almeno 1,3 volte il cerchio che racchiude i cavi; tiri da un pozzetto ogni 150 m al massimo, raggio di curvatura in posa ≥ 20 volte il diametro del cavo.
- **Quante fibre**: almeno tre volte quelle usate (4, 8, 12...). Le scorte costano centesimi al metro, uno scavo nuovo no.
- **Capo remoto all'aperto**: un media converter da ufficio lavora da 0 a 40 °C. Al cancello serve uno **switch industriale** (−40…75 °C) su barra DIN, in un quadretto IP66 con alimentatore a 48 V regolato a 53–54 V, interruttore differenziale e scaricatore (SPD).
- **PoE** (IEEE 802.3af/at): dati e alimentazione nello stesso cavo di rete. Lo switch riserva la potenza della **classe** (15,4 W fino alla classe 3, 30 W la classe 4), non quella consumata.
- Un bel vantaggio della fibra sui 500 m: **isolamento galvanico**. Niente differenze di potenziale tra le terre dei due edifici e niente sovratensioni da fulmine portate dal cavo.
