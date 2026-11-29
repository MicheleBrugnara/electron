# Interruttori, potenziometri, lampadine e batterie

## Interruttore

Collega o scollega due punti del circuito. Chiuso è quasi un filo (qui 10 mΩ di resistenza di contatto), aperto è quasi un isolante (1 GΩ).

In ElectrON si apre e si chiude con **Spazio**, o con un clic sul simbolo quando è già selezionato. Guarda come cambiano subito tensioni e correnti.

## Potenziometro

Un resistore con un terzo terminale, il **cursore**, che scorre lungo la pista. Divide la resistenza totale R in due parti:

R(A–cursore) = R · x  e  R(cursore–B) = R · (1 − x)

dove x è la posizione da 0 a 1. Collegato tra alimentazione e massa è un **partitore regolabile**: il cursore dà una tensione da 0 alla tensione piena. Usato con due soli terminali è una resistenza variabile (reostato).

## Lampadina

Il filamento è una resistenza. Dai dati di targa si ricava quella a caldo:

R = V² / P

Una lampadina da 12 V 5 W ha circa 29 Ω. A tensione più bassa dissipa meno potenza (P = V² / R) e fa meno luce: in ElectrON l'alone cresce con la potenza. Il filamento vero a freddo ha una resistenza circa 10 volte più bassa, per questo all'accensione assorbe un picco di corrente.

## Batteria

Un generatore di tensione con una **resistenza interna** r in serie. A vuoto ai morsetti c'è la tensione nominale; con un carico che assorbe la corrente I la tensione scende:

V = E − r · I

Una pila alcalina da 9 V ha circa 1,5 Ω: con 100 mA perde già 0,15 V. La massima corrente, in cortocircuito, è E / r.

## Da provare in ElectrON

Collega una batteria da 9 V, un interruttore e una lampadina da 12 V 5 W. Chiudi l'interruttore e guarda la percentuale di potenza nel multimetro. Poi metti un potenziometro come partitore e misura il cursore con il voltmetro.
