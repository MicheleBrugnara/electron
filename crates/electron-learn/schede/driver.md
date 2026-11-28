# Driver di gate

Il gate di un MOSFET di potenza non consuma corrente in continua, ma è un condensatore (Ciss, da centinaia di pF a qualche nF). Per accendere e spegnere in fretta bisogna caricarlo e scaricarlo con **correnti di picco di ampere**. Un pin di un microcontrollore ne dà qualche decina di mA: il MOSFET commuta lentamente e scalda.

## Cosa fa un driver come il TC4420

- Riceve un segnale logico a 3,3 o 5 V.
- Lo porta alla sua alimentazione (tipicamente 10–15 V), così il MOSFET è pienamente acceso e ha la Rds(on) minima del datasheet (misurata a Vgs = 10 V).
- Eroga fino a 6 A di picco, con una resistenza d'uscita di circa 2,5 Ω.

Il TC4429 è uguale ma invertente.

## Il tempo di commutazione

Con una resistenza di gate Rg, il gate si carica con costante di tempo:

τ ≈ (Rout + Rg) · Ciss

Più è lento, più tempo il MOSFET passa nella zona in cui ha insieme tensione e corrente, cioè dove dissipa. A 20 kHz conta già.

## Come lo simula ElectrON

Il driver è un comparatore con soglia, alimentazione e resistenza d'uscita come parametri. Il MOSFET di ElectrON non ha capacità interne: per vedere la carica del gate aggiungi un condensatore tra gate e source pari alla Ciss del datasheet, come nel modello di progetto.

## Da provare in ElectrON

Inserisci il modello "Driver di gate per un MOSFET di potenza", poi collega il gate direttamente al GPIO saltando il driver: il gate arriva solo a 3,3 V e l'IRF540N, che ha la soglia a 3 V, resta quasi spento.
