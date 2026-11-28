# Modello: driver di gate per un MOSFET di potenza

Per commutare correnti importanti, anche ad alta frequenza, si usa un MOSFET di potenza "normale" come l'IRF540N, che vuole 10 V sul gate. Il microcontrollore dà 3,3 V: in mezzo serve un driver.

## Lo schema

- **GPIO dell'ESP32** in PWM a 20 kHz (sopra la soglia dell'udibile, tipico per motori e LED).
- **TC4420** alimentato a 12 V: trasforma 0/3,3 V in 0/12 V ed eroga fino a 6 A di picco.
- **Rg = 10 Ω:** limita il picco, smorza le oscillazioni dovute ai collegamenti e regola la velocità di commutazione.
- **2,2 nF tra gate e source:** rappresenta la capacità d'ingresso Ciss dell'IRF540N (circa 2 nF dal datasheet). Il MOSFET di ElectrON non ha capacità interne, quindi la aggiungiamo a mano.
- **Carico da 2 Ω a 12 V:** 6 A.

## I conti da fare

- Costante di tempo del gate: τ = (2,5 Ω + 10 Ω) · 2,2 nF ≈ 28 ns. Il fronte dura circa 3τ, meno di 100 ns, contro un periodo di 50 µs.
- Potenza di pilotaggio: P = Qg · Vdrive · f ≈ 70 nC · 12 V · 20 kHz ≈ 17 mW nel driver.
- Conduzione: Rds(on) · I² ≈ 0,044 Ω · 36 A² ≈ 1,6 W, a cui si aggiungono le perdite di commutazione. Serve un dissipatore.

## Cosa guardare nella simulazione

Il gate (da 0 a 12 V, con i fronti arrotondati dalla capacità) e il drain, che scende a circa 0,26 V: 6 A per 44 mΩ.

## Prova a cambiare

- Togli il driver e collega il GPIO direttamente alla resistenza di gate: con 3,3 V l'IRF540N resta quasi spento.
- Porta Rg a 1 kΩ e guarda quanto rallentano i fronti.
