# Linee di trasmissione: impedenza, perdite, riflessioni

Un filo è solo un filo finché è corto rispetto alla lunghezza d'onda. Quando supera circa **λ/10** la tensione non è più la stessa lungo tutto il conduttore: il segnale viaggia come un'onda, impiega un tempo a percorrerlo e, se in fondo trova qualcosa di diverso da quello che si aspetta, torna in parte indietro. Da quel momento il cavo è una **linea di trasmissione**.

| Frequenza | λ nel vuoto | λ in un coassiale (v = 0,66 c) | λ/10 |
|---|---|---|---|
| 50 Hz | 6000 km | 4000 km | 400 km |
| 100 MHz | 3 m | 2 m | 20 cm |
| 2,4 GHz | 12,5 cm | 8,2 cm | 8 mm |
| 1 Gbit/s (fronti da 100 ps) | | | pochi cm di pista |

Nei circuiti digitali conta il **tempo di salita**, non la frequenza di clock: una pista è "lunga" quando il ritardo supera circa un sesto del fronte.

## Il modello: L e C distribuite

Un tratto di linea lungo dx ha un'induttanza L'·dx (il campo magnetico attorno ai conduttori) e una capacità C'·dx (il campo elettrico tra di essi), più le perdite R' (rame) e G' (dielettrico). Da qui:

- **impedenza caratteristica** Z0 = √(L'/C'): il rapporto tra tensione e corrente di un'onda che viaggia in un verso solo. Non è una resistenza: una linea da 50 Ω senza perdite non scalda niente;
- **velocità** v = 1/√(L'C') = c/√εr: nei cavi con PE pieno il 66 % della luce, con PE espanso l'80–88 %;
- **ritardo** τ = 1/v: 5 ns/m nell'RG-58, 3,9 ns/m nell'LMR-400.

## Z0 dalla geometria

| Linea | Formula | Esempio |
|---|---|---|
| coassiale | Z0 = 60/√εr · ln(D/d) | RG-58: d 0,9 mm, D 2,95 mm, PE → 50 Ω |
| bifilare | Z0 = 120/√εr · arccosh(s/d) | piattina TV: 300 Ω |
| doppino | come il bifilare, εr ≈ 2 | coppia di un cavo dati: 100 Ω |
| microstriscia | Hammerstad e Jensen | FR-4 1,6 mm: pista da 3 mm → 50 Ω |

Z0 dipende dal **rapporto** tra le misure, non dalle misure: un 50 Ω esiste in tutti i diametri. Il diametro decide le perdite e la potenza.

**Perché 50 Ω?** In un coassiale ad aria la perdita minima è a 77 Ω e la potenza massima a 30 Ω: 50 è il compromesso adottato da radio, antenne e strumenti. La TV usa 75 Ω perché in ricezione conta solo perdere poco; le reti dati usano coppie bilanciate da 100 Ω.

## Le perdite

L'attenuazione di un cavo si scrive bene come α(f) = k1·√f + k2·f (dB/100 m):

- **k1·√f**: il rame. Ad alta frequenza la corrente scorre solo sulla pelle del conduttore (**effetto pelle**: 6,6 µm a 100 MHz nel rame), quindi la resistenza cresce come √f;
- **k2·f**: il dielettrico, che a ogni ciclo dissipa un po' di energia (tan δ). Domina sopra qualche GHz.

Un cavo più grosso ha più superficie di rame e perde meno. Esempi a 2,4 GHz (datasheet): RG-58 circa 100 dB/100 m, H155 49, LMR-400 22, Ecoflex 15 circa 15.

Ricorda: **3 dB = metà potenza, 10 dB = un decimo**. 20 m di RG-58 a 2,4 GHz lasciano arrivare all'antenna l'1 % della potenza.

## Riflessioni

Se il carico ZL non è uguale a Z0, una parte dell'onda torna indietro:

- **coefficiente di riflessione** Γ = (ZL − Z0)/(ZL + Z0), complesso, |Γ| ≤ 1;
- **VSWR** = (1 + |Γ|)/(1 − |Γ|): il rapporto tra massimi e minimi dell'onda stazionaria;
- **return loss** RL = −20·log|Γ| dB: quanto è più debole l'onda riflessa;
- **perdita per disadattamento** = −10·log(1 − |Γ|²) dB.

| VSWR | |Γ| | Return loss | Potenza riflessa | Perdita |
|---|---|---|---|---|
| 1,0 | 0 | ∞ | 0 % | 0 dB |
| 1,5 | 0,2 | 14 dB | 4 % | 0,18 dB |
| 2,0 | 0,33 | 9,5 dB | 11 % | 0,51 dB |
| 3,0 | 0,5 | 6 dB | 25 % | 1,25 dB |

Casi estremi: **corto** Γ = −1 (l'onda torna capovolta), **aperto** Γ = +1 (torna uguale), **adattato** Γ = 0 (non torna niente).

### L'onda stazionaria

Onda diretta e riflessa si sommano: dove sono in fase la tensione vale 1 + |Γ|, dove sono in opposizione 1 − |Γ|. Massimi e minimi distano **λ/4**. Con il corto e l'aperto i minimi sono zeri veri.

### Il cavo che "nasconde" il disadattamento

La riflessione percorre il cavo due volte, quindi arriva alla radio attenuata di 2 × la perdita del cavo. Con 3 dB di cavo, un'antenna a VSWR 3 si legge in stazione come VSWR 1,7. Il rosmetro in basso è ottimista: misura sempre all'antenna, o togli la perdita del cavo dal return loss.

### Impedenza riportata

All'ingresso di una linea lunga l il carico si vede trasformato:

Zin = Z0 · (ZL + Z0·tanh γl) / (Z0 + ZL·tanh γl)

Casi utili: **λ/2** ripete il carico; **λ/4** lo inverte (Zin = Z0²/ZL, il trasformatore a quarto d'onda); uno **stub** in corto o aperto è una reattanza pura, come nella carta di Smith.

## Nel tempo: il gradino e il TDR

Un gradino da un generatore con resistenza Rs entra nella linea con ampiezza Vs·Z0/(Rs + Z0), arriva al carico dopo τ·l, si riflette con ΓL, torna al generatore dove si riflette con ΓS, e così via (diagramma a traliccio). La tensione sale a gradini fino al valore finale Vs·RL/(Rs + RL).

Un **TDR** (riflettometro nel dominio del tempo) manda un gradino e guarda cosa torna: un salto in su è un aumento di impedenza (aperto, connettore lento), uno in giù una diminuzione (corto, cavo schiacciato). La distanza del guasto è v·t/2. I certificatori di rete e i NanoVNA in modalità TDR fanno proprio questo.

## Scegliere un cavo

1. **Impedenza**: quella di sorgente e carico (50, 75, 100 Ω).
2. **Perdita ammessa**: dal bilancio del collegamento (radio), dai livelli alla presa (TV, CEI 100-7: almeno 45–47 dBµV), dalla norma (Ethernet, TIA-568).
3. **Il cavo più economico che basta**, con un po' di margine.
4. **Potenza**: sotto la metà del massimo di datasheet (che vale a 40 °C con carico adattato).
5. **Connettori**: N all'esterno, SMA su moduli e interni, F per la TV, RJ45 per i dati. Ogni coppia aggiunge 0,05–0,2 dB.
6. **Posa**: guaina PE o anti UV all'esterno, raggio di curvatura minimo, connettori nastrati.

## Ethernet in rame

| Velocità | Banda | Categoria | Lunghezza |
|---|---|---|---|
| 1000BASE-T | 100 MHz | Cat 5e | 100 m |
| 2,5GBASE-T | 100 MHz | Cat 5e | 100 m |
| 5GBASE-T | 250 MHz | Cat 6 | 100 m |
| 10GBASE-T | 500 MHz | Cat 6A (Cat 6 fino a 55 m) | 100 m |

Il canale di 100 m sono 90 m posati più 10 m di bretelle. Oltre servono uno switch in mezzo o la **fibra ottica**.
