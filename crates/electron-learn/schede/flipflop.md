# Flip-flop D

Il flip-flop è la memoria più piccola: conserva un bit. Il **flip-flop D** (74HC74) ha:

- un ingresso dati **D**;
- un ingresso di **clock** (il triangolino nel simbolo);
- le uscite **Q** e **Q̄**, sempre opposte.

Sul **fronte di salita** del clock, cioè nell'istante in cui passa da 0 a 1, Q copia il valore di D. Per il resto del tempo Q non cambia, qualunque cosa faccia D.

## Che cosa ci si costruisce

- **Divisore per 2:** collega Q̄ a D. A ogni fronte Q si inverte, quindi esce un'onda quadra a metà frequenza del clock.
- **Contatore:** più divisori in cascata, ognuno col clock preso da Q̄ del precedente. Apri l'esempio "Contatore a 2 bit (74HC74)": Q1 e Q2 contano 0, 1, 2, 3 e ricominciano. È il principio dei contatori come il 74HC393.
- **Registro a scorrimento:** il Q di un flip-flop sul D del successivo, tutti con lo stesso clock. A ogni fronte i bit avanzano di una posizione (74HC595).
- **Sincronizzatore:** "campiona" un segnale esterno sul clock del sistema, così il resto del circuito lo vede cambiare solo in istanti precisi.

## Tempi da rispettare

Nei componenti veri D deve restare fermo per un po' prima del fronte (**setup**, circa 15 ns per l'HC) e un po' dopo (**hold**, circa 3 ns). Se non succede, il flip-flop può restare per un attimo indeciso (**metastabilità**). In ElectrON questi tempi non sono simulati: D viene letto nell'istante del fronte.

## Come lo simula ElectrON

- All'accensione Q parte da 0.
- Il fronte viene riconosciuto confrontando il clock tra due passi consecutivi del transitorio. Le uscite cambiano al passo successivo al fronte. È un ritardo di un passo, come nelle porte.
- I piedini SET e RESET del 74HC74 non ci sono: si intendono inattivi.
