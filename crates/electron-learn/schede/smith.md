# La carta di Smith

La carta di Smith è il modo in cui chi lavora a radiofrequenza "vede" le impedenze. Non è un grafico di R e X: è il piano del **coefficiente di riflessione** Γ, cioè di quanto segnale torna indietro da un carico.

Γ = (Z − Z0) / (Z + Z0)

con Z0 l'impedenza di riferimento, quasi sempre **50 Ω**. Γ è un numero complesso con modulo tra 0 e 1, quindi ogni carico passivo cade dentro un cerchio di raggio 1.

## Come si legge

- **Il centro** è Z = Z0: adattamento perfetto, niente riflessione.
- **Il bordo** è |Γ| = 1: tutto torna indietro. A sinistra c'è il corto circuito (Z = 0), a destra il circuito aperto (Z = ∞).
- **I cerchi** che toccano il punto di destra sono a **resistenza costante**. Il cerchio che passa per il centro è r = 1, cioè R = Z0.
- **Gli archi** che partono dal punto di destra sono a **reattanza costante**. Quelli in alto sono induttivi (X > 0), quelli in basso capacitivi (X < 0).
- I numeri sulla carta sono **normalizzati**: z = Z / Z0. Con Z0 = 50 Ω, "r = 2" vuol dire 100 Ω.
- La **distanza dal centro** è |Γ|. Il cerchio tratteggiato passa per il punto d'ingresso: tutti i punti su quel cerchio hanno lo stesso VSWR.

## Le misure che ne derivano

- **VSWR** = (1 + |Γ|) / (1 − |Γ|). Vale 1 se l'adattamento è perfetto.
- **Return loss** = −20·log10|Γ| dB. 10 dB vuol dire che torna indietro il 10 % della potenza, 20 dB l'1 %.
- **|S11|** in dB è la stessa cosa con il segno meno: −10 dB, −20 dB.
- **Perdita per disadattamento** = −10·log10(1 − |Γ|²): la potenza che non arriva al carico.

Una regola pratica: per un'antenna BLE si cerca almeno 10 dB di return loss (VSWR < 2) su tutta la banda 2,400–2,4835 GHz.

## Gli elementi spostano il punto in modo preciso

Il bello della carta è che ogni componente fa muovere il punto lungo una curva nota.

| Elemento | Dove si muove | Verso |
|---|---|---|
| L in serie | cerchio a R costante | in alto (orario) |
| C in serie | cerchio a R costante | in basso (antiorario) |
| L in parallelo | cerchio a G costante | in alto (antiorario) |
| C in parallelo | cerchio a G costante | in basso (orario) |
| linea da Z0 | cerchio attorno al centro | orario, 2θ |

I **cerchi a conduttanza costante** sono quelli delle resistenze ruotati di mezzo giro: accendi "griglia delle ammettenze" per vederli. Per gli elementi in parallelo conviene ragionare in ammettenze Y = 1/Z, perché si sommano.

Un tratto di linea lungo θ gradi ruota il punto di 2θ attorno al centro: un **quarto d'onda** (90°) fa mezzo giro, e trasforma Z in Z0²/Z. È il trasformatore a λ/4.

## Progettare un adattamento a L

1. Scegli il carico (o clicca sulla carta).
2. Guarda dove sta il punto rispetto al cerchio r = 1 e al cerchio g = 1 (quello delle ammettenze).
3. Con un elemento in serie o in parallelo portalo su uno dei due cerchi che passano per il centro.
4. Con il secondo elemento scivola fino al centro.

ElectrON calcola tutte le soluzioni nel pannello "Reti a L". Ce ne sono di solito due per ogni disposizione: una **passa-basso** (L in serie, C in parallelo), che attenua anche le armoniche del trasmettitore, e una **passa-alto**. Il **Q** del nodo intermedio dice quanto è stretta la banda: Q alto vuol dire adattamento perfetto in un punto ma traccia lunga nella banda.

## Valori di commercio

I valori esatti non si comprano. A 2,4 GHz si usano induttori multistrato **0402** (per esempio Murata LQG15HS) e condensatori **C0G 0402** (Murata GJM15), che esistono a passi di 0,1 nH e 0,1 pF sotto i 10 nH/pF. ElectrON arrotonda a questi valori e ricalcola il return loss che si ottiene davvero. Con le frecce ▲▼ accanto a un elemento passi al valore di commercio vicino e vedi il punto muoversi.

## Che cosa non è simulato

- **Parassiti e perdite**: un induttore da 0402 ha un Q finito (30–60 a 2,4 GHz) e una risonanza propria; un condensatore ha l'induttanza delle piazzole. Nei progetti veri si usano i modelli .s2p dei costruttori.
- **Le piste del PCB** sono anch'esse linee di trasmissione: pochi millimetri a 2,4 GHz sono già decine di gradi.
- Il carico fuori dalla frequenza di progetto è approssimato: la sua reattanza cresce come quella di un induttore (o cala come quella di un condensatore). Un'antenna vera ha una curva più complessa, che si misura con un analizzatore vettoriale (VNA).
