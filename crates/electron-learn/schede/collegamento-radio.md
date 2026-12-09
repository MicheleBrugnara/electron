# Progettare un collegamento radio

Un collegamento radio funziona se al ricevitore arriva abbastanza segnale rispetto al rumore, per una percentuale di tempo sufficiente. Tutto il progetto è un conto in decibel, il **bilancio di collegamento**: si parte dalla potenza del trasmettitore, si aggiungono i guadagni, si tolgono le perdite e si confronta con la sensibilità del ricevitore.

## 1. Dalle specifiche allo standard

Le domande da farsi all'inizio:

- **Quanto lontano?** Decine di metri (BLE, Zigbee, Wi-Fi), chilometri (LoRa, ponti radio), la copertura dell'operatore (LTE-M, NB-IoT).
- **Quanti dati?** Pochi byte all'ora (contatori), un flusso audio, video.
- **Con che energia?** A batteria per anni o collegato alla rete.
- **Dove?** In casa i muri pesano, in città gli edifici, all'aperto la curvatura della Terra.
- **Che frequenze si possono usare?** In Europa le bande libere (ERC 70-03) hanno limiti di potenza e a volte di **ciclo di lavoro**: a 868 MHz si trasmette per l'1 % del tempo.

Frequenza e bit rate si contendono la portata: a parità di tutto, raddoppiare la frequenza costa 6 dB nello spazio libero (con antenne di pari guadagno), raddoppiare il bit rate costa 3 dB di sensibilità.

## 2. Il canale

**Spazio libero (Friis).** La potenza si diluisce sulla superficie di una sfera:

L = 20·log10(4π·d/λ)  →  a 2,4 GHz: 40 dB a 1 m, 100 dB a 1 km.

L'attenuazione cresce di **20 dB per decade** di distanza.

**Due raggi.** Sopra un terreno piano arriva anche il raggio riflesso, in opposizione di fase. Oltre la distanza d_c = 4π·h_t·h_r/λ l'attenuazione cresce di **40 dB per decade** e non dipende più dalla frequenza: alzare le antenne aiuta più di tutto.

**Zona di Fresnel.** L'energia viaggia in un ellissoide attorno alla linea di vista. A metà percorso il raggio della prima zona è r₁ = √(λ·d/4). Va tenuta libera almeno al 60 %; sui chilometri si aggiunge la curvatura terrestre (d²/8kR, con k = 4/3).

**Dentro gli edifici (ITU-R P.1238).** L = 20·log10(f[MHz]) + N·log10(d) − 28 + pareti. N vale circa 28 in casa, 30 in ufficio, 21 in un capannone; una parete in laterizio toglie 5–10 dB, il cemento armato di più.

**In città (Okumura-Hata).** Formula empirica, ricavata da misure, per macrocelle da 150 MHz a 2 GHz, con l'altezza della stazione base e del terminale. A 900 MHz e 1 km con la base a 30 m fa circa 126 dB: 34 dB più dello spazio libero.

## 3. L'evanescenza (fading)

Il valore del modello è una **mediana**. Attorno ci sono:

- l'**ombra lenta**: edifici, alberi, muri. In dB è gaussiana (lognormale), con scarto tipo σ da 2 a 10 dB;
- gli **echi veloci** (multipath): le copie del segnale si sommano con fasi a caso. Senza raggio diretto la potenza segue la distribuzione di **Rayleigh**: per avere il segnale il 99 % del tempo servono 20 dB in più della mediana. Con un raggio diretto forte (Rice) molto meno.

Il **margine di evanescenza** è quanto si tiene da parte: con σ complessivo e disponibilità p, M = σ·Q⁻¹(1 − p). Al 99 % Q⁻¹ = 2,33; al 90 % 1,28. La diversità (due antenne distanti mezza lunghezza d'onda) ne recupera buona parte.

## 4. Il ricevitore: rumore e sensibilità

Ogni resistore a temperatura ambiente genera rumore: **kT = −174 dBm/Hz**. In una banda B il rumore è −174 + 10·log10(B): −114 dBm in 1 MHz, −123 dBm in 125 kHz.

La **cifra di rumore** NF dice quanto il ricevitore peggiora il rapporto segnale/rumore. La **sensibilità** è il segnale minimo per la qualità voluta:

S = −174 + 10·log10(B) + NF + SNR richiesto

**Formula di Friis per il rumore.** In una catena di blocchi:

F = F1 + (F2 − 1)/G1 + (F3 − 1)/(G1·G2) + …

Il primo blocco pesa più di tutti. Per questo l'LNA va **vicino all'antenna**: ogni dB di cavo o di filtro davanti all'LNA si somma alla cifra di rumore, dopo l'LNA quasi non conta.

**Il compromesso del filtro.** Un filtro davanti all'LNA costa la sua perdita in cifra di rumore, ma impedisce che i trasmettitori fuori banda (telefoni, Wi-Fi, LTE) saturino l'LNA. Senza filtro l'LNA amplifica tutto.

**Linearità.** Un ricevitore deve reggere anche i segnali forti: un nodo vicino, un disturbatore. Il **P1dB** è dove il guadagno cala di 1 dB; l'**IIP3** è il punto d'intercetta del terz'ordine, che decide i prodotti d'intermodulazione. Riportato all'ingresso, l'IIP3 della catena peggiora col guadagno davanti:

1/IIP3 = 1/IIP3₁ + G1/IIP3₂ + …

Più guadagno davanti = meno rumore ma meno linearità. La **dinamica libera da spurie** SFDR = 2/3·(IIP3 − rumore) riassume il compromesso.

## 5. Il trasmettitore

La potenza irradiata è l'**EIRP** = potenza al connettore + guadagno d'antenna. La legge limita l'EIRP (100 mW a 2,4 GHz), non la potenza del chip: con un'antenna da 8 dBi bisogna abbassare la potenza della radio. In ricezione invece il guadagno d'antenna è pulito: per questo nelle bande con il limite di EIRP le antenne direttive aiutano soprattutto dal lato che riceve.

Con le modulazioni d'ampiezza (QAM, OFDM) il **PA** deve restare lineare: si lavora qualche dB sotto la compressione (**back-off**), altrimenti la costellazione si deforma e cresce lo spettro fuori canale.

## 6. Il bilancio

P_ricevuta = P_tx − perdite_tx + G_tx − L_percorso + G_rx

Margine = P_ricevuta − sensibilità − margine di evanescenza

Un margine positivo vuol dire che il collegamento funziona per la disponibilità voluta. Se è negativo si recuperano dB con:

- antenne più direttive (puntate) o più alte;
- un LNA a basso rumore vicino all'antenna;
- un modo più lento (meno bit rate = più sensibilità);
- più potenza, entro il limite di legge;
- meno cavo: a 2,4 GHz un RG-58 perde circa 1 dB al metro.

## 7. Compatibilità tra componenti

Prima di montare una catena:

- **frequenza**: ogni blocco deve coprire la banda (attenzione ai filtri SAW, strettissimi);
- **impedenza**: tutto a 50 Ω; le radio con uscita differenziale vogliono un **balun**; un'antenna con ROS 2:1 perde 0,5 dB;
- **livelli**: la radio deve pilotare il PA senza saturarlo, l'LNA non deve saturare la radio quando i nodi sono vicini;
- **alimentazione**: tensioni compatibili (o un regolatore) e la corrente di picco in trasmissione, che spesso decide la batteria;
- **norme**: EIRP, ciclo di lavoro, antenna integrata dove richiesta (PMR446).

I valori del catalogo di ElectrON sono tipici: prima di comprare, controlla sempre il datasheet aggiornato e il progetto di riferimento del costruttore.
