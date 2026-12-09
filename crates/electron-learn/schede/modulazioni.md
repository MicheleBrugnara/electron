# Modulazioni e capacità del canale

Modulare vuol dire mettere l'informazione su una portante a radiofrequenza cambiandone l'ampiezza, la frequenza o la fase. La scelta decide quanta banda serve, quanto segnale serve per una data qualità e quanto deve essere lineare l'amplificatore.

## Modulazioni analogiche

Il messaggio (voce, musica) ha banda W. La qualità si misura con l'SNR in uscita in funzione di γ = S/(N0·W), il rapporto che si avrebbe trasmettendo in banda base.

| Modulazione | Banda | SNR in uscita |
|---|---|---|
| AM con portante (m = 1) | 2W | γ/3 (−4,8 dB): la portante non porta informazione |
| DSB a portante soppressa | 2W | γ |
| SSB | W | γ, con metà banda |
| FM con indice β | 2(β + 1)W (Carson) | 1,5·β²·γ sopra soglia |

La **FM** scambia banda con qualità: con β = 5 guadagna 15,7 dB sulla banda base. Ma ha una **soglia**: quando il rapporto portante/rumore nella banda di Carson scende sotto circa 10 dB compaiono gli "scatti" e la qualità crolla di colpo. L'AM peggiora piano piano, la FM resta pulita fino alla soglia e poi si perde.

Nei ricetrasmettitori la sensibilità si dà con il **SINAD di 12 dB**: il segnale con cui la voce è comprensibile.

## Modulazioni digitali

Si confrontano con **Eb/N0**, l'energia per bit diviso la densità di rumore: un numero che non dipende dal bit rate. Il legame con l'SNR nella banda B:

SNR = Eb/N0 · (Rb / B)

Le principali, con la BER su un canale con rumore bianco (AWGN):

- **OOK** (acceso/spento) e **FSK non coerente**: semplicissime, ricevitore senza fase; BER ≈ ½·e^(−Eb/2N0). Servono circa 13,4 dB per 10⁻⁵.
- **GFSK** del Bluetooth LE: una FSK con impulsi gaussiani, spettro compatto, ampiezza costante (il PA può saturare).
- **BPSK, QPSK**: BER = Q(√(2·Eb/N0)), 9,6 dB per 10⁻⁵. La QPSK porta 2 bit per simbolo nella stessa banda con lo stesso Eb/N0.
- **M-PSK, M-QAM**: più punti nella costellazione = più bit per hertz, ma i punti sono più vicini e serve più Eb/N0 (16-QAM circa 13,4 dB, 64-QAM circa 17,8 dB per 10⁻⁵). Sono modulazioni d'ampiezza: vogliono un PA lineare.
- **Ortogonali non coerenti** (M-FSK, i codici dell'802.15.4, i chirp della **LoRa**): più simboli = **meno** Eb/N0, ma più banda per bit. La LoRa con SF12 usa 4096 simboli diversi e riceve a 20 dB **sotto** il rumore, al prezzo di 293 bit/s in 125 kHz.
- **OFDM** (Wi-Fi, LTE): tante sottoportanti strette in QAM, una sopra l'altra. Contro gli echi è robusta (ogni sottoportante vede un canale piatto), ma il segnale ha picchi alti: il PA lavora 6–9 dB sotto la saturazione.

**La codifica di canale** (convoluzionale, turbo, LDPC) aggiunge bit di ridondanza e abbassa l'Eb/N0 richiesto di 3–7 dB: il **guadagno di codifica**.

**La perdita di realizzazione.** I ricevitori veri non arrivano alla curva teorica: filtri più larghi del necessario (per la tolleranza del quarzo), sincronizzazione, demodulatori semplificati. Confrontando la sensibilità del datasheet con la teoria, ElectrON mostra quanti dB perde ogni chip.

## Il limite di Shannon

Nessuna modulazione e nessun codice possono trasmettere senza errori sopra la **capacità**:

C = B · log2(1 + SNR)

Con un'efficienza spettrale η = Rb/B il minimo Eb/N0 è (2^η − 1)/η: con η → 0 vale **−1,6 dB**, il limite assoluto. Per η = 1 bit/s/Hz serve 0 dB, per η = 6 (come la 64-QAM) quasi 10 dB.

Il piano efficienza spettrale – Eb/N0 mostra le due strade:

- **limitate in banda** (QAM, OFDM): tanti bit per hertz, tanto SNR. Si usano quando la banda è cara (Wi-Fi, cellulare, ponti radio);
- **limitate in potenza** (FSK, LoRa, spettro espanso): poca efficienza ma poco segnale. Si usano a batteria e lontano.

Le modulazioni non codificate stanno a 8–10 dB dal limite; i codici moderni (turbo, LDPC) arrivano a meno di 1 dB.
