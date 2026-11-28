# Porte logiche

Una porta logica guarda le tensioni ai suoi ingressi, decide se ciascuna è uno **0** o un **1** e mette in uscita il risultato di una funzione logica.

| A | B | AND | NAND | OR | NOR | XOR |
|---|---|-----|------|----|-----|-----|
| 0 | 0 | 0 | 1 | 0 | 1 | 0 |
| 0 | 1 | 0 | 1 | 1 | 0 | 1 |
| 1 | 0 | 0 | 1 | 1 | 0 | 1 |
| 1 | 1 | 1 | 0 | 1 | 0 | 0 |

La NOT ha un solo ingresso e lo inverte. NAND e NOR sono **universali**: con sole NAND si può costruire qualsiasi altra funzione.

## Il simbolo IEC

In Italia si usa il simbolo rettangolare: dentro c'è la funzione (**&** per AND, **≥1** per OR, **=1** per XOR, **1** per il buffer), e un pallino sull'uscita indica che è negata. Così una NAND è un rettangolo con **&** e il pallino.

## Livelli e famiglie

Non tutte le tensioni sono 0 o 1. Ogni famiglia logica ha le sue soglie:

- **74HC** (CMOS, 2–6 V): a 5 V un ingresso è basso sotto 1,5 V e alto sopra 3,5 V; in mezzo commuta attorno a metà alimentazione. Le uscite reggono circa 4 mA restando vicine ai livelli.
- **74LVC** (1,65–5,5 V): pensata per i 3,3 V dei microcontrollori moderni, con uscite da 24 mA. Gli ingressi tollerano 5 V: è il modo più semplice per **abbassare un segnale da 5 V a 3,3 V**.
- **74HCT**: come la HC, ma con soglie TTL (0,8 V e 2 V). Serve quando un'uscita a 3,3 V deve pilotare un circuito a 5 V.

In ElectrON l'alimentazione di porte e flip-flop è un parametro: le uscite vanno da 0 V (massa) alla tensione impostata, attraverso la loro resistenza d'uscita. Per questo un'uscita caricata troppo scende sotto il livello alto: prova un 74HC04 con 220 Ω verso massa.

## Il trigger di Schmitt

Un ingresso normale, con un segnale lento o rumoroso, può commutare più volte mentre attraversa la soglia. Il **trigger di Schmitt** ha due soglie: sale a 1 solo sopra la soglia alta e torna a 0 solo sotto quella bassa. La differenza si chiama **isteresi**.

Serve per pulire i segnali dei pulsanti, squadrare sinusoidi e costruire un oscillatore con una sola porta: apri l'esempio "Oscillatore con 74HC14". Il condensatore si carica attraverso la resistenza finché supera la soglia alta, l'uscita scatta a 0 e il condensatore si scarica fino alla soglia bassa, e così via. Il periodo è circa

T = R·C·(ln((Vcc − V−)/(Vcc − V+)) + ln(V+/V−))

cioè circa 0,8·R·C per un 74HC14 a 5 V.

## Come le simula ElectrON

- Il punto di lavoro usa una versione "sfumata" della funzione, così anche una porta con un ingresso a metà soglia ha un risultato.
- Nel transitorio ogni porta decide la sua uscita guardando gli ingressi **al passo precedente**: il ritardo di propagazione è quindi un passo di simulazione. Nei componenti veri è di circa 10 ns. Per questo un anello di porte invertenti oscilla al ritmo del passo, non a quello vero.
- Le soglie di porte diverse differiscono un po' (±2%), come nei componenti veri. Così un latch fatto con due NAND sceglie da che parte stare invece di restare in bilico.
