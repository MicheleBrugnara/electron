# Modello: MOSFET low-side da 3,3 V con diodo di ricircolo

Come accendere un motore, un relè o una striscia di LED a 12 V da un pin a 3,3 V.

## Lo schema

- **MOSFET a canale N sul lato basso** (tra carico e massa): il source sta a massa, quindi la Vgs è proprio la tensione del pin.
- **MOSFET a livello logico:** con 3,3 V deve essere già ben acceso. L'AO3400 ha la soglia a circa 1 V e la Rds(on) garantita a Vgs = 2,5 V. Un IRF540N, con la soglia a 3 V, a 3,3 V resterebbe quasi spento.
- **100 Ω sul gate:** limita il picco di corrente dal pin quando carica la capacità del gate.
- **10 kΩ tra gate e massa:** tiene spento il MOSFET mentre il microcontrollore si avvia e i pin sono ancora flottanti.
- **Diodo di ricircolo** (SS34) in parallelo al carico: quando il MOSFET si spegne, l'induttanza del motore vuole continuare a far passare corrente. Senza diodo la tensione sul drain sale finché qualcosa si rompe, quasi sempre il MOSFET.

## I conti da fare

- Corrente: 12 V / 10 Ω = 1,2 A.
- Potenza nel MOSFET: Rds(on) · I² ≈ 0,05 Ω · 1,44 A² ≈ 70 mW. Nessun dissipatore.
- Il diodo deve reggere la stessa corrente del carico: uno Schottky da 3 A va bene.

## Cosa guardare nella simulazione

Gate (PWM a 1 kHz) e drain. Quando il MOSFET si spegne il drain sale a circa 12,45 V, cioè 12 V più la caduta del diodo, e non oltre: il diodo sta facendo il suo lavoro.

## Prova a cambiare

- Elimina il diodo: la simulazione mostra cosa succede al drain. In un circuito vero il MOSFET non sopravvive a lungo.
- Sostituisci l'AO3400 con l'IRF540N e guarda il multimetro sul MOSFET.
