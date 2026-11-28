# Pin d'uscita di un microcontrollore

Un pin GPIO configurato come uscita è un piccolo interruttore che collega il piedino all'alimentazione (livello alto) o alla massa (livello basso). Non è un generatore ideale: ha una **resistenza d'uscita** di qualche decina di ohm, quindi più corrente gli chiedi, più la tensione si allontana da VDD o da 0 V.

## Cosa dice il datasheet

Il datasheet dà VOH (tensione minima a livello alto) e VOL (massima a livello basso) a una certa corrente. Da lì si ricava la resistenza d'uscita:

Rout ≈ (VDD − VOH) / IOH

- **ATmega328P** (Arduino Uno): 5 V, circa 40 Ω, livelli garantiti fino a 20 mA.
- **ESP32:** 3,3 V, circa 25 Ω, 20 mA.
- **RP2040** (Raspberry Pi Pico): 3,3 V, circa 170 Ω, 4 mA con l'impostazione predefinita.
- **STM32F103:** 3,3 V, circa 50 Ω, 8 mA.
- **FT232RL, pin TXD:** 3,3 V, circa 500 Ω, 2 mA.

Oltre la corrente garantita i livelli logici non sono più assicurati, e oltre il massimo assoluto il chip si danneggia. Conta anche la corrente **totale** di tutti i pin insieme.

## Regola pratica

Un pin di un MCU comanda un LED, la base di un transistor, il gate di un MOSFET a livello logico o un altro ingresso logico. Un motore, un relè o una striscia di LED **mai direttamente**: serve un transistor, un MOSFET o un driver.

## Come lo simula ElectrON

Il pin è un generatore tra 0 V e VDD con la resistenza d'uscita in serie. Con duty cycle 100% è sempre alto, con 0% sempre basso; nel mezzo è un PWM. Il firmware non è simulato: arriverà con la parte digitale.

## Da provare in ElectrON

Inserisci il modello "LED su un GPIO" e cambia il microcontrollore in RP2040: il multimetro ti avvisa che stai chiedendo troppa corrente al pin.
