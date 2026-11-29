# Antenne: impedenza, diagramma e guadagno

Un'antenna trasforma la potenza che viaggia su una linea in un'onda nello spazio, e viceversa. Si descrive con due gruppi di parametri: quelli **circuitali** (come la vede la radio) e quelli **di radiazione** (dove manda la potenza).

## Impedenza, VSWR e return loss

Vista dal connettore, l'antenna è un'impedenza Z = R + jX che cambia con la frequenza.

- **R** contiene la **resistenza di radiazione** (la potenza che diventa onda) e quella di **perdita** (che diventa calore).
- **X** è zero alla **risonanza**. Un dipolo è risonante quando è lungo poco meno di λ/2.
- Rispetto ai 50 Ω della radio si misurano il **VSWR** e il **return loss**, come nella carta di Smith. Di solito si chiede VSWR < 2 (RL > 10 dB) su tutta la banda.

Con "Adattala nella carta di Smith" ElectrON porta l'impedenza calcolata nello strumento Smith, dove si progetta la rete a L (a 2,4 GHz di solito un "π" di tre componenti 0402 lasciato sul PCB per l'accordo finale).

## Diagramma di radiazione

Il diagramma dice quanta potenza va in ogni direzione, in dB rispetto al massimo.

- **Piano E**: quello che contiene il campo elettrico (per un dipolo verticale, il piano verticale).
- **Piano H**: quello perpendicolare.
- **Larghezza del fascio a −3 dB** (HPBW): l'angolo tra i due punti a metà potenza.

| Antenna | Direttività | Diagramma |
|---|---|---|
| isotropa (ideale) | 0 dBi | uguale ovunque |
| dipolo λ/2 | 2,15 dBi | ciambella attorno al filo |
| monopolo λ/4 su piano infinito | 5,15 dBi | mezza ciambella sopra il piano |
| patch | 6–8 dBi | un lobo davanti, niente dietro |

## Direttività, efficienza e guadagno

- **Direttività** D: quanto il diagramma concentra la potenza rispetto a un'antenna isotropa. Dipende solo dalla forma.
- **Efficienza** η: la frazione di potenza che viene davvero irradiata. Le antenne chip e le patch su FR4 stanno spesso tra il 40 e il 70 %.
- **Guadagno** G = η·D, in **dBi**. È il numero da mettere nel bilancio del collegamento.
- **Area efficace** Ae = λ²·G / (4π): quanta "superficie" raccoglie l'antenna in ricezione. A 2,4 GHz un dipolo ha circa 20 cm².

## Il collegamento: la formula di Friis

Nello spazio libero, la potenza ricevuta è

P_rx = P_tx + G_tx + G_rx − 20·log10(4π·d / λ)

A 2,44 GHz l'ultimo termine vale circa 40 dB a 1 metro e cresce di 20 dB ogni volta che la distanza si moltiplica per 10 (6 dB ogni raddoppio). Un chip BLE a 0 dBm con sensibilità −95 dBm ha 95 dB di bilancio: in teoria qualche centinaio di metri, in casa molto meno, per muri, persone e riflessioni.

## La patch

È un rettangolo di rame sopra un piano di massa, separato da un dielettrico (per esempio l'FR4 del PCB).

- Il lato **L** risonante è circa λ/2 nel dielettrico, un po' più corto per i campi che escono dai bordi.
- Il lato **W** decide la resistenza al bordo (200–300 Ω) e un po' la banda.
- Per avere 50 Ω si alimenta con un **inserto**: la resistenza scende come cos² della profondità.
- La banda è stretta (pochi %) e cresce con lo spessore del substrato.

Le patch sono comode per le **schiere**: si stampano tutte uguali sul PCB.

## Schiere e angolo d'arrivo (AoA)

Con più antenne in fila, distanti d, un segnale che arriva dall'angolo θ raggiunge ciascuna con un ritardo diverso. Tra due antenne vicine lo sfasamento è

Δφ = 2π·d·sin(θ) / λ

Misurando Δφ si ricava θ: è il principio dell'**AoA del Bluetooth 5.1** (Direction Finding). Il trasmettitore aggiunge al pacchetto un tono costante (CTE), e il ricevitore, per esempio un nRF52833 o un nRF5340, commuta velocemente tra le antenne della schiera campionando I e Q.

- Con **d = λ/2** (circa 61 mm a 2,44 GHz) ogni angolo tra −90° e +90° dà una fase diversa. Con d più grande si hanno **ambiguità**: angoli diversi con la stessa fase.
- La precisione è massima davanti alla schiera (θ ≈ 0°) e peggiora ai lati, dove sin θ cambia poco.
- Il **fattore di schiera** (curva verde) mostra anche quanto la schiera "ascolta" in ogni direzione se si sommano i segnali con una fase scelta: è il beamforming.

Nelle schiere vere conta anche l'**accoppiamento** tra antenne vicine e la differenza di fase dei commutatori RF: per questo si calibra.

## Che cosa non è simulato

- Il dipolo è calcolato con il metodo della forza elettromotrice indotta: va bene per fili sottili e lunghezze sotto 0,9 λ.
- La patch usa formule approssimate (linea di trasmissione e cavità): sbagliano di qualche %, e un progetto vero si rifinisce con un simulatore elettromagnetico e poi con il VNA.
- Il piano di massa, il contenitore e la mano di chi tiene il dispositivo spostano la risonanza anche di decine di MHz. Per questo si lascia una rete di accordo sul PCB.
