# I motori elettrici

## Il motore asincrono trifase

È il motore dell'industria: pompe, ventilatori, nastri, compressori. Robusto, senza spazzole, costa poco.

Le tre fasi dello **statore** creano un **campo magnetico rotante** alla velocità di **sincronismo**

n0 = 60 · f / p

con p le coppie polari: a 50 Hz un motore a 2 poli gira a 3000 giri/min, a 4 poli a 1500, a 6 poli a 1000. Il campo induce correnti nelle barre del **rotore a gabbia**, e le correnti con il campo danno la coppia.

Il rotore non raggiunge mai il sincronismo: se girasse alla stessa velocità del campo non ci sarebbe induzione e nemmeno coppia. La differenza relativa è lo **scorrimento**

s = (n0 − n) / n0

che a pieno carico vale il 2-5 %: un 4 poli gira a circa 1450 giri/min.

## Il circuito equivalente di Steinmetz

Il motore si studia come un trasformatore con il secondario che gira: R1 e X1 per lo statore, Xm per la magnetizzazione, X2' e **R2'/s** per il rotore. Quel termine R2'/s contiene tutto: la potenza che lo attraversa è quella che passa al rotore, e la parte (1 − s) diventa potenza meccanica.

## La curva coppia-velocità

- **da fermo** (s = 1) c'è la **coppia di spunto**, con una corrente di spunto di 6-8 volte la nominale;
- salendo di velocità la coppia cresce fino alla **coppia massima** (2,5-3,5 volte la nominale);
- poi scende rapidamente fino a zero al sincronismo. In questo tratto ripido sta il funzionamento normale: la velocità cambia poco con il carico.

I rotori veri hanno barre profonde o a doppia gabbia: da fermo la corrente si addensa sulla superficie, la resistenza sale e la coppia di spunto cresce. Lo strumento lo rappresenta con il parametro "barre profonde".

## Il carico e il punto di lavoro

Il motore gira alla velocità in cui la sua coppia **uguaglia** quella del carico:

- carico a **coppia costante** (nastro, argano, compressore a pistoni): chiede la stessa coppia anche da fermo, l'avviamento è il momento critico;
- carico a **coppia quadratica** (pompe centrifughe, ventilatori): da fermo chiede pochissimo, la coppia cresce con il quadrato della velocità.

Se la coppia del carico supera la massima il motore si ferma (**stallo**) e assorbe la corrente di spunto: la protezione termica deve intervenire.

## L'avviamento

- **Diretto**: il più semplice, ma la corrente di spunto fa calare la tensione per tutti. Va bene per motori piccoli.
- **Stella-triangolo**: il motore, fatto per lavorare a triangolo, parte a stella. Ogni avvolgimento vede 230 V invece di 400 V, e coppia e corrente di linea diventano **un terzo**. Va bene solo se il carico da fermo chiede poco (pompe, ventilatori).
- **Inverter**: varia frequenza e tensione insieme (V/f costante). La curva si sposta e mantiene la stessa forma: si parte con la corrente nominale e la velocità si regola a piacere. Su pompe e ventilatori fa risparmiare molta energia, perché la potenza scende con il cubo della velocità.

## Rendimento e fattore di potenza

Un motore lavora bene vicino al carico nominale. A vuoto il **cos φ** crolla (la corrente magnetizzante resta) e il **rendimento** scende: un motore sovradimensionato spreca energia e peggiora il fattore di potenza dell'impianto. Le classi di rendimento IE1-IE4 (norma IEC 60034-30-1) sono obbligatorie in Europa: dal 2021 i motori da 0,75 a 1000 kW devono essere almeno IE3.

## Il motore in corrente continua

Nei piccoli motori a magneti permanenti (giocattoli, motoriduttori, robot) la fisica è lineare. Con k la costante del motore:

- la forza controelettromotrice vale E = k · ω;
- la coppia vale T = k · I;
- l'armatura ha resistenza Ra, quindi V = E + Ra · I.

Ne segue che la velocità **cala in linea retta** con la coppia, da quella a vuoto V/k alla **coppia di stallo** k·V/Ra, dove il motore è fermo e assorbe V/Ra. La potenza resa è massima a metà della coppia di stallo, il rendimento è massimo molto più vicino al vuoto. La velocità si regola con la tensione, in pratica con il **PWM** di un ponte H.

## Nello strumento

- Scegli un motore di esempio o scrivi i parametri del circuito equivalente.
- La curva azzurra è la coppia del motore, quella rosa il carico, la verde tratteggiata la corrente.
- Prova l'avviamento stella-triangolo con un carico a coppia costante, e l'inverter a frequenze diverse.
