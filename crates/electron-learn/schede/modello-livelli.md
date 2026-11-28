# Modello: adattamento di livello 5 V → 3,3 V

Collegare il TX di un Arduino Uno (5 V) all'RX di un ESP32 (3,3 V) direttamente può danneggiare l'ESP32: i suoi ingressi non tollerano 5 V.

## La soluzione più semplice: un partitore

Vout = Vin · R2 / (R1 + R2)

Con R1 = 1,8 kΩ e R2 = 3,3 kΩ: 5 V · 3,3 / 5,1 ≈ 3,24 V. Nella simulazione l'uscita arriva a circa 3,2 V, perché anche la resistenza d'uscita del pin (40 Ω) entra nel partitore.

- **Valori non troppo alti:** l'ingresso del ricevitore ha qualche pF di capacità; con resistenze da 100 kΩ i fronti diventano lenti e a 115 200 baud i bit si deformano.
- **Valori non troppo bassi:** il pin che trasmette deve fornire 5 V / 5,1 kΩ ≈ 1 mA. Va bene.
- **Funziona in un verso solo.** Per segnali bidirezionali come l'I²C serve un traslatore con MOSFET (il classico BSS138) o un chip dedicato.

## Nell'altro verso

Da 3,3 V verso 5 V di solito non serve niente: un ATmega328P a 5 V legge come alto qualsiasi tensione sopra 0,6 · VDD = 3 V. Il margine però è piccolo.

## Prova a cambiare

Aumenta la frequenza del PWM e la resistenza R1 fino a 100 kΩ, poi aggiungi un condensatore da 10 pF verso massa sull'uscita per rappresentare l'ingresso dell'ESP32: guarda come si arrotondano i fronti.
