# Segnali reali: dal file allo spettro

I segnali di prova sono puliti e lunghi quanto serve. Quelli veri arrivano da un registratore, da un oscilloscopio, da un Arduino o da una simulazione, e hanno sempre qualche sorpresa. Questa scheda è la lista di controllo da seguire nello strumento "Il tuo segnale".

## Da dove arrivano

- **WAV**: il formato dell'audio. Dentro c'è già la frequenza di campionamento; i campioni sono interi a 8, 16, 24 o 32 bit (riportati tra −1 e +1, cioè in "frazioni di fondo scala") oppure in virgola mobile. Un file stereo ha due canali: si analizzano uno alla volta.
- **CSV**: il formato degli strumenti e dei fogli di calcolo. Se la prima colonna è il tempo, fs si ricava dal passo (fs = 1/Δt); altrimenti va scritta a mano. Il punto e virgola con la virgola decimale è il formato di Excel in italiano, la virgola con il punto quello inglese: si riconoscono da soli.
- **Simulazione**: il pulsante "Analizza in Segnali" dell'oscilloscopio porta qui le tracce del transitorio. Il passo di calcolo diventa il periodo di campionamento: scegli un passo almeno dieci volte più piccolo del periodo più veloce che ti interessa, e una durata che contenga molti periodi.

## Prima di guardare lo spettro

1. **Controlla fs.** Uno spettro con le righe nel posto sbagliato quasi sempre vuol dire una fs sbagliata: tutte le frequenze scalano dello stesso fattore.
2. **Guarda la forma d'onda.** Tratti piatti in cima e in fondo sono saturazione (clipping): generano armoniche che non c'erano. Un'onda tutta da una parte ha una forte componente continua.
3. **Guarda la durata.** La risoluzione è Δf = fs/N = 1/T: per separare due righe a 1 Hz di distanza servono più di un secondo di segnale, qualunque sia fs.

## Lo spettro medio

Lo spettro di un unico tratto lungo è molto "rumoroso": ogni bin del rumore oscilla in modo casuale. Dividendo il segnale in tratti, calcolando lo spettro di ciascuno e facendo la media (il metodo di **Welch**) il pavimento diventa liscio e le righe deboli emergono, al prezzo di una risoluzione più bassa (quella del singolo tratto). Lo strumento usa tratti fino a 16384 campioni e ne media fino a 32.

Le **righe principali** sono i picchi sopra il pavimento di almeno 20 dB, scartando quelli troppo vicini a uno più alto (il vibrato di una voce o il rumore attorno a una riga ne creerebbero tanti finti).

## Filtrare un segnale vero

1. Progetta il filtro nella scheda Filtri **con la stessa fs del segnale**: i filtri digitali ragionano in frazioni di fs, e con una fs diversa tutte le frequenze di taglio si spostano.
2. Applicalo con "Con il filtro di Filtri" e confronta forme d'onda e spettri.
3. Ricorda il **ritardo**: un FIR a fase lineare ritarda tutto di (N−1)/2 campioni, un IIR ritarda in modo diverso alle diverse frequenze (guarda il ritardo di gruppo nella scheda Filtri). Nei primi istanti il filtro si sta "caricando": il transitorio iniziale non è un difetto del segnale.
4. Un notch stretto toglie un ronzio a frequenza fissa; un passa banda toglie insieme deriva lenta e rumore alto. Per l'ECG si usa proprio 0,5–40 Hz, per la voce al telefono 300–3400 Hz.

## Salvare

- **WAV**: per ascoltare il risultato. I campioni oltre ±1 verrebbero tosati, quindi se il segnale è più grande lo strumento lo riscala.
- **CSV**: tempo, ingresso e filtrato in colonne, col punto e virgola e la virgola decimale, pronto per un foglio di calcolo.

## Errori tipici

| Sintomo | Causa probabile |
|---|---|
| Righe nel posto sbagliato | fs sbagliata |
| Tante armoniche dispari inattese | saturazione dell'ingresso |
| Riga enorme a 0 Hz | componente continua o deriva lenta |
| Pavimento che sale verso le basse frequenze | rumore 1/f o deriva |
| Righe a 50, 100, 150 Hz | ronzio di rete e sue armoniche |
| Righe che "rimbalzano" a frequenze strane | aliasing: mancava il filtro prima dell'ADC |
