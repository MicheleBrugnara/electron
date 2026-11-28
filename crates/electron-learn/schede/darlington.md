# Coppia Darlington

Due transistor bipolari: l'emettitore del primo comanda la base del secondo. Si comportano come un unico transistor con guadagno enorme:

β ≈ β1 · β2 (spesso più di 1000)

## Pregi e difetti

- **Pregio:** basta una corrente di base minuscola, quindi la si comanda direttamente da un pin di un microcontrollore anche per correnti di ampere.
- **Vbe doppia:** per accenderlo servono circa 1,2–1,4 V tra base ed emettitore, non 0,7 V.
- **Non satura del tutto:** Vce(sat) = Vce del primo + Vbe del secondo, circa 0,8–1 V. Con 2 A sul carico dissipa 2 W: serve spesso un dissipatore. Un MOSFET a livello logico scalda molto meno.

## Le resistenze interne

I Darlington di potenza come il TIP120 hanno due resistenze tra base ed emettitore (8 kΩ e 120 Ω). Servono a spegnerlo in fretta e a non farlo accendere per le correnti di dispersione. Effetto collaterale: con correnti di base piccole il guadagno crolla, perché le resistenze "rubano" corrente.

## L'ULN2003

Contiene sette Darlington, ognuno con 2,7 kΩ in ingresso (quindi si collega direttamente a un pin a 3,3 o 5 V) e un diodo di ricircolo verso il piedino COM. In ElectrON trovi un canale: il diodo verso COM aggiungilo tu, è proprio la parte che si dimentica più spesso.

## Da provare in ElectrON

Inserisci il modello "Relè pilotato da un transistor", sostituisci il BC547 con un ULN2003 e togli la resistenza di base: funziona lo stesso, perché la resistenza è dentro il chip.
