# Schemi e quadri elettrici

## Lo schema unifilare

Nello schema **unifilare** ogni linea è disegnata con un solo tratto, qualunque sia il numero dei conduttori: è il modo più compatto per descrivere un quadro. Il numero di conduttori si indica con dei **trattini obliqui** sulla linea: due per fase e neutro, quattro per tre fasi e neutro.

Si legge dall'alto in basso:

1. la **fornitura**: tensione, sistema di distribuzione (TT o TN) e corrente di corto circuito presunta, che il distributore dichiara (di solito 4,5 o 6 kA per le forniture domestiche);
2. l'**interruttore generale**, a volte con il differenziale generale;
3. le **sbarre**, da cui partono i circuiti;
4. una **colonna per circuito**: protezione, eventuale differenziale, linea e utenza;
5. sotto, la **tabella** con i dati di ogni linea: è la parte che serve a chi monta il quadro e a chi lo collauda.

## I simboli (IEC 60617, CEI EN 60617)

| Simbolo | Significato |
|---|---|
| contatto con la croce | interruttore automatico (magnetotermico) |
| rettangolo sul conduttore | fusibile |
| ellisse sul conduttore, tratteggio verso la lama | differenziale: il toroide che sente la corrente di guasto e apre l'interruttore |
| cerchio con la croce | punto luce |
| semicerchio | presa |
| cerchio con la M | motore, con 1~ o 3~ |
| rettangolo con lo zig-zag | resistenza di riscaldamento |

Il tratteggio indica un **collegamento meccanico**: il differenziale non interrompe da solo, comanda l'apertura dei contatti.

## Bilanciare le fasi

In una fornitura trifase i circuiti monofase si distribuiscono sulle tre fasi in modo che le correnti siano simili. Lo squilibrio fa scorrere corrente nel neutro e fa intervenire il generale prima del necessario. Un metodo pratico: si ordinano i circuiti dal più potente al meno potente e si mette ciascuno sulla fase in quel momento più scarica. ElectrON fa così.

## La contemporaneità

Non tutti i carichi funzionano insieme: forno, lavatrice e piano a induzione raramente sono tutti accesi al massimo. La corrente del generale si calcola con la potenza installata moltiplicata per il **coefficiente di contemporaneità**, tipicamente 0,5-0,7 nelle abitazioni e 0,7-0,9 nelle officine.

## Le sigle dei cavi

- **FS17** 450/750 V: cordina unipolare in PVC a bassa emissione di fumi, la più usata nei tubi delle case (ha sostituito l'N07V-K).
- **FG16(O)R16** 0,6/1 kV: cavo in gomma EPR con guaina, per posa interrata o all'esterno.
- **3G2,5** vuol dire tre conduttori da 2,5 mm² con il giallo-verde (fase, neutro e protezione); **5G** sono tre fasi, neutro e protezione.

## Le classi dei differenziali

- **AC**: vede solo correnti di guasto alternate. Ormai si usa poco.
- **A**: vede anche le correnti pulsanti degli apparecchi con raddrizzatore. È il minimo per le case.
- **F**: anche le frequenze miste degli inverter monofase (lavatrici, condizionatori, pompe di calore monofase).
- **B**: anche la corrente continua: inverter trifase, colonnine di ricarica, fotovoltaico senza trasformatore.

Un differenziale di tipo **S** (selettivo) a monte di altri da 30 mA interviene in ritardo: con un guasto apre solo quello del circuito.

## Unifilare, multifilare, fronte quadro

- Lo **schema unifilare** disegna ogni circuito con un solo tratto: le barrette sulla linea dicono quanti conduttori ci sono. È lo schema del progetto, quello che si allega alla dichiarazione di conformità.
- Lo **schema multifilare** disegna ogni conduttore: le sbarre L1, L2, L3 e N, i poli degli interruttori uniti dal comando meccanico tratteggiato, i differenziali attraversati da tutti i conduttori attivi, la morsettiera **X1** con i morsetti numerati e il PE che va al collettore. È lo schema per chi cabla il quadro.
- Il **fronte quadro** mostra i dispositivi sulle guide DIN. Un modulo è largo 17,5 mm: un magnetotermico 1P+N occupa 2 moduli, un quadripolare 4, un differenziale puro 2 o 4. Il centralino si sceglie con almeno il **20 % di moduli liberi** per gli ampliamenti, come chiede la buona regola d'arte.

## Il potere di interruzione

Ogni interruttore deve saper aprire la corrente di corto circuito che può arrivare nel punto in cui è installato: il suo **potere di interruzione Icu** (4,5, 6 o 10 kA per i modulari) deve essere almeno uguale alla corrente presunta all'origine.

## Nel programma

L'area **Schemi** disegna lo schema unifilare, il multifilare e il fronte di un quadro su fogli A3 con il cartiglio: si passa dall'uno all'altro con le linguette sopra il foglio. Ogni circuito è verificato con le stesse regole dell'area Impianti: le celle in rosso sono le verifiche non superate. Il pulsante **PDF** salva tutti i fogli come sono a schermo, con la cornice e il cartiglio compilato nel pannello a sinistra. Il pulsante **Dimensiona** sceglie per un circuito la sezione e la protezione più piccole che superano tutte le verifiche.
