# Il timer 555

Il 555 è uno dei circuiti integrati più venduti di sempre. Con due resistenze e un condensatore fa da oscillatore o da temporizzatore.

## Dentro il 555

- Un **partitore** di tre resistenze uguali fissa due soglie: 1/3 e 2/3 della tensione d'alimentazione.
- Il comparatore di **TRIG** accende l'uscita quando TRIG scende sotto 1/3 di VCC.
- Il comparatore di **THR** (threshold) spegne l'uscita quando THR supera 2/3 di VCC.
- Un **latch** ricorda quale dei due è scattato per ultimo. Se scattano tutti e due, vince il trigger.
- Il transistor di **scarica** (DIS) collega DIS a massa quando l'uscita è bassa.

## Astabile (oscillatore)

R1 va dall'alimentazione a DIS, R2 da DIS al condensatore, e TRIG e THR sono collegati al condensatore. Il condensatore si carica attraverso R1 + R2 fino a 2/3 di VCC, poi si scarica attraverso R2 (DIS è a massa) fino a 1/3, e si ricomincia.

- tempo alto: t1 = 0,693 · (R1 + R2) · C
- tempo basso: t2 = 0,693 · R2 · C
- frequenza: f = 1,44 / ((R1 + 2·R2) · C)
- duty cycle: (R1 + R2) / (R1 + 2·R2), sempre sopra il 50%

Con R1 = 1 kΩ, R2 = 10 kΩ e C = 100 nF si ottengono circa 686 Hz. Apri l'esempio "Oscillatore astabile con NE555" e guarda il condensatore oscillare tra 3 V e 6 V con 9 V d'alimentazione. Le soglie sono proporzionali all'alimentazione, quindi la frequenza non dipende da VCC.

Per un LED che lampeggia una volta al secondo: R1 = 1 kΩ, R2 = 68 kΩ, C = 10 µF.

## Monostabile (temporizzatore)

DIS e THR sono collegati al condensatore, con una resistenza R verso l'alimentazione, e TRIG è tenuto alto. Un impulso basso su TRIG accende l'uscita, che resta alta per

T = 1,1 · R · C

poi si spegne da sola.

## NE555 o TLC555?

- **NE555** (bipolare): da 4,5 a 16 V, uscita robusta fino a 200 mA, ma il livello alto è circa 1,7 V sotto l'alimentazione e consuma 3 mA anche a riposo. Nelle commutazioni assorbe picchi di corrente: metti un condensatore da 100 nF tra VCC e GND, vicino al chip.
- **TLC555** (CMOS): da 2 a 15 V, consumo di 170 µA, uscita quasi da 0 a VCC. Va bene a 3,3 V e con le batterie, ma eroga meno corrente.

## Come lo simula ElectrON

Il reset è collegato all'alimentazione e il piedino CTRL è libero. I comparatori vengono controllati a ogni passo del transitorio, quindi la commutazione avviene con al massimo un passo di ritardo: per misurare bene la frequenza, usa un passo almeno cento volte più corto del periodo.
