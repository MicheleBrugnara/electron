# Il PLC e il linguaggio a contatti

## Che cos'è un PLC

Il **PLC** (controllore logico programmabile) è il computer industriale che ha sostituito i quadri a relè. Ai suoi **ingressi** si collegano pulsanti, selettori, finecorsa, fotocellule e contatti dei relè termici; alle sue **uscite** le bobine dei teleruttori, le lampade e le elettrovalvole. Quello che nel quadro a relè era il cablaggio, nel PLC è il **programma**.

Gli indirizzi si scrivono come nei PLC più diffusi nelle scuole:

- **I0.0 … I1.7**: ingressi (byte 0 e 1, bit da 0 a 7);
- **Q0.0 … Q1.7**: uscite;
- **M0.0 …**: merker, bit interni di memoria;
- **T1 …**: temporizzatori; **C1 …**: contatori.

## Il ciclo di scansione

Il PLC ripete senza sosta lo stesso ciclo, che dura pochi millisecondi:

1. **legge gli ingressi** e li copia nell'immagine di processo;
2. **esegue il programma** dall'alto in basso, segmento dopo segmento, usando l'immagine: se un segmento scrive un bit, i segmenti più in basso vedono già il valore nuovo;
3. **scrive le uscite**.

Due conseguenze pratiche: l'**ordine dei segmenti conta**, e una bobina scritta in due segmenti vale solo per l'ultimo (è un errore classico: si usano Set e Reset o un merker).

## Il linguaggio a contatti (ladder)

Il **ladder** (IEC 61131-3, linguaggio LD) disegna il programma come uno schema a relè: la corrente scorre dalla rotaia di sinistra a quella di destra attraverso i contatti.

- **Contatto NA** ┤ ├: chiuso quando il bit vale 1.
- **Contatto NC** ┤/├: chiuso quando il bit vale 0.
- **Fronte di salita P** e **di discesa N**: chiusi per una sola scansione quando il bit cambia.
- Contatti **in serie** fanno un AND, **in parallelo** un OR.
- **Bobina** ( ): il bit segue il segmento. **Set (S)** e **Reset (R)**: il bit resta come è stato messo.

## NA o NC nel programma?

I pulsanti di **arresto**, i **relè termici** e i **finecorsa** di sicurezza si collegano con un contatto **NC**: a riposo l'ingresso vale 1. Nel programma si usa allora un contatto **NA** di quell'ingresso. Così, se un filo si interrompe, l'ingresso va a 0 e la macchina si ferma: è la **sicurezza intrinseca**, la stessa regola dei quadri a relè.

## L'autoritenuta

Il pulsante di marcia è premuto solo per un attimo. Per tenere acceso il motore si mette in **parallelo** al pulsante un contatto della bobina stessa (Q0.0): appena la bobina si eccita, il contatto la tiene alimentata. L'arresto, in serie, interrompe il circuito.

## Temporizzatori e contatori

- **TON**, ritardo all'eccitazione: l'uscita Q va a 1 quando l'ingresso è rimasto a 1 per il tempo **PT**. Se l'ingresso cade prima, il tempo riparte da zero. ET è il tempo trascorso.
- **TOF**, ritardo alla diseccitazione: Q va subito a 1 e ci resta per PT dopo che l'ingresso è tornato a 0 (la luce delle scale).
- **TP**, impulso: Q a 1 per PT dal fronte di salita, qualunque cosa faccia poi l'ingresso.
- **CTU**, contatore: conta i fronti di salita dell'ingresso; Q va a 1 quando il conteggio CV arriva a PV. Il Reset lo azzera. **CTD** conta all'indietro da PV.

## Gli esempi

- **Marcia-arresto**: l'autoritenuta e la sicurezza intrinseca.
- **Teleinvertitore**: due teleruttori che invertono il senso di rotazione, con gli **interblocchi** (mai tutti e due chiusi: sarebbe un corto circuito tra due fasi) e i finecorsa.
- **Stella-triangolo**: il motore parte a stella, con un terzo della corrente di spunto, e dopo qualche secondo passa a triangolo; tra i due teleruttori c'è una **pausa** di commutazione.
- **Semaforo**: temporizzatori in cascata e un **oscillatore** fatto con due TON per il giallo lampeggiante.
- **Nastro con conteggio**: un CTU conta i pezzi e ferma il nastro a scatola piena.

## Nel programma

Nell'area **PLC** i pulsanti del quadro sono a sinistra: quelli a impulso vanno **tenuti premuti** con il mouse, i selettori restano dove li metti. Il PLC è in RUN: i contatti chiusi e i fili sotto tensione diventano verdi, i temporizzatori mostrano il tempo trascorso. **Ferma** e **Passo** eseguono una scansione alla volta, per vedere i fronti che durano una scansione sola. Un clic su un contatto, una bobina o il titolo di un segmento permette di modificarlo; **PDF** stampa il programma su fogli A3 con il cartiglio e la tabella delle variabili.
