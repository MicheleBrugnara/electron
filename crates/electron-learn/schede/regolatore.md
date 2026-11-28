# Regolatori di tensione lineari e LDO

Un regolatore lineare fornisce una tensione fissa partendo da una tensione più alta. Funziona come una resistenza variabile in serie al carico, che si aggiusta da sola: tutta la differenza di tensione diventa calore.

## I parametri che contano

- **Tensione d'uscita:** 3,3 V, 5 V…, oppure regolabile.
- **Dropout:** la minima differenza tra ingresso e uscita. Un 7805 vuole almeno 2 V in più (7 V per avere 5 V). Un **LDO** (low dropout) si accontenta di molto meno: l'MCP1700 regola con 178 mV.
- **Corrente di riposo Iq:** quella che consuma il regolatore stesso. 5 mA per un AMS1117, 1,6 µA per un MCP1700: su un oggetto a batteria fa la differenza tra mesi e giorni.
- **Corrente massima** e **potenza dissipata:**

P = (Vin − Vout) · Iout + Vin · Iq

Esempio: da 12 V a 3,3 V con 300 mA si dissipano 2,6 W. Troppi per un AMS1117 senza dissipatore: meglio un convertitore switching, oppure scendere prima a 5 V.

## I condensatori

Ogni regolatore vuole un condensatore in ingresso e uno in uscita, vicini ai piedini. Molti LDO sono **instabili** senza il condensatore d'uscita giusto (valore e ESR: guarda il datasheet). In ElectrON la stabilità non è simulata, ma i condensatori mettili lo stesso.

## L'LM317 regolabile

Mantiene 1,25 V tra OUT e ADJ. Con un partitore R1 (tra OUT e ADJ) e R2 (tra ADJ e massa):

Vout = 1,25 V · (1 + R2 / R1) + Iadj · R2

Con R1 = 240 Ω e R2 = 720 Ω si ottengono 5 V.

## Come lo simula ElectrON

L'uscita vale la tensione nominale finché l'ingresso supera l'uscita di almeno il dropout; sotto, segue l'ingresso meno il dropout. Ci sono la corrente di riposo e una piccola resistenza d'uscita. Non sono simulati il limite di corrente, la protezione termica e la stabilità.

## Da provare in ElectrON

Inserisci il modello "Alimentazione 5 V → 3,3 V con LDO" e abbassa l'ingresso a 4 V: il multimetro sul regolatore ti dice che è andato in dropout.
