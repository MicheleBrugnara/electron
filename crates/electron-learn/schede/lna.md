# Amplificatore a basso rumore (LNA)

L'LNA è il primo stadio dopo l'antenna di un ricevitore. Deve amplificare un segnale debolissimo aggiungendo meno rumore possibile, perché il rumore del primo stadio decide la sensibilità di tutta la catena (formula di Friis):

F_tot = F1 + (F2 − 1) / G1 + (F3 − 1) / (G1·G2) + …

Se il primo stadio ha un buon guadagno G1, il rumore degli stadi dopo conta poco.

## I parametri S

A radiofrequenza un transistor non si descrive con β o gm, ma con i **parametri S**, che si misurano con un analizzatore vettoriale a 50 Ω:

- **S11**: quanto riflette l'ingresso;
- **S21**: il guadagno in avanti (|S21|² in dB è il guadagno con 50 Ω da tutte e due le parti);
- **S12**: quanto dell'uscita torna all'ingresso. È piccolo, ma è quello che può far oscillare;
- **S22**: quanto riflette l'uscita.

Sono numeri complessi e cambiano con la frequenza e con la polarizzazione. I costruttori li danno nei file **Touchstone .s2p**, spesso con i **parametri di rumore**: NFmin, Γopt e Rn.

## Stabilità

Un amplificatore oscilla se una porta "riflette più di quanto riceve": |Γin| > 1 o |Γout| > 1. Dipende dalla sorgente Γs e dal carico ΓL che il transistor vede.

- Il **fattore K di Rollett**: con K > 1 e |Δ| < 1 (Δ = S11·S22 − S12·S21) il transistor è **incondizionatamente stabile**: nessuna sorgente o carico passivo lo fa oscillare.
- Il **criterio μ**: μ > 1 dice la stessa cosa con un numero solo, e più è grande più si è al sicuro.
- Se K < 1 è **potenzialmente instabile**. I **cerchi di stabilità** separano sulla carta i Γ buoni da quelli che fanno oscillare: in ElectrON la parte pericolosa è puntinata di rosso.

Quasi tutti i transistor RF a 2,4 GHz hanno K < 1: hanno tanto guadagno e un po' di S12. Si stabilizzano con una piccola resistenza in serie o in parallelo sull'uscita, o con un'induttanza sull'emettitore (degenerazione), che aiuta anche l'adattamento d'ingresso.

## Guadagno

- **Guadagno di trasduttore** G_T: la potenza che arriva al carico divisa per quella che la sorgente potrebbe dare. È quello vero, con le reti scelte.
- **MAG** (guadagno massimo disponibile): con K > 1, adattando in modo coniugato tutte e due le porte (Γs = Γin*, ΓL = Γout*).
- **MSG** (guadagno massimo stabile) = |S21/S12|: il limite quando K < 1.
- I **cerchi di guadagno disponibile** (piano di Γs) e **di guadagno operativo** (piano di ΓL) uniscono i punti con lo stesso guadagno, come le curve di livello di una cartina.

## Rumore

La cifra di rumore NF dipende solo da Γs:

F = Fmin + 4·rn·|Γs − Γopt|² / ((1 − |Γs|²)·|1 + Γopt|²)

- **Γopt** è la sorgente che dà il rumore minimo NFmin.
- **rn** = Rn / Z0 dice quanto velocemente il rumore peggiora allontanandosi da Γopt.
- I **cerchi di rumore** uniscono i Γs con la stessa NF.

## Il compromesso

Γopt di solito **non** coincide con Γin*: o si ha il rumore minimo, o l'ingresso adattato e il guadagno massimo. Il progetto si fa sulla carta:

1. guarda dove stanno Γopt e i cerchi di guadagno, lontano dalle zone rosse;
2. scegli Γs tra Γopt e il guadagno massimo (spesso a 0,1–0,2 dB da NFmin);
3. scegli ΓL = Γout* per avere il massimo guadagno con quel Γs, controllando che sia stabile;
4. progetta le reti d'ingresso e d'uscita che trasformano 50 Ω in Γs e ΓL.

ElectrON fa i passi 3 e 4 da solo: con "Obiettivo" scegli rumore minimo, guadagno massimo o a mano, e il pannello a sinistra propone le reti a L con i valori di commercio.

## Per il BLE a 2,4 GHz

I SoC Nordic (nRF52, nRF53, nRF54) hanno già l'LNA dentro il chip, con una cifra di rumore di pochi dB. Un LNA esterno (o un front-end come i Nordic nRF21540, o Skyworks e Qorvo per il 2,4 GHz) serve per aumentare la portata, oppure in un array di antenne per l'**AoA**, dove conta anche che tutti i canali abbiano lo stesso ritardo di fase.

## Che cosa non è simulato

- La rete di polarizzazione e i condensatori di blocco, che toccano anche l'adattamento.
- Le perdite degli induttori: davanti all'LNA, ogni 0,1 dB di perdita si somma direttamente alla cifra di rumore.
- La linearità (punto di compressione a 1 dB, IP3), che conta quando vicino c'è un trasmettitore forte, come il Wi-Fi.
