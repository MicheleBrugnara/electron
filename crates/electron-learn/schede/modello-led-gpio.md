# Modello: LED su un GPIO

Il primo circuito di ogni progetto con un microcontrollore, ma con i conti fatti per bene.

## La resistenza

R = (VOH − Vled) / Iled − Rout

- VOH: la tensione del pin a livello alto (3,3 V per un ESP32).
- Vled: circa 1,8–2 V per un LED rosso, 2,8–3,2 V per uno blu o bianco.
- Iled: 5 mA bastano per un LED da indicazione moderno; 20 mA è il massimo tipico.
- Rout: la resistenza d'uscita del pin (circa 25 Ω per l'ESP32), spesso trascurabile.

Con 3,3 V, LED rosso e 5 mA: R = (3,3 − 1,85) / 0,005 − 25 ≈ 265 Ω → **270 Ω** (E12).

## Attenzione

- Un LED blu a 3,3 V ha pochissimo margine: la corrente dipende moltissimo dalla Vled reale.
- Controlla la corrente **garantita** del pin: 4 mA per l'RP2040 con l'impostazione predefinita.
- Per regolare la luminosità si usa il PWM, non la resistenza.

## Prova a cambiare

- Porta il duty cycle del GPIO al 25% e guarda il PWM sull'oscilloscopio.
- Cambia il microcontrollore in RP2040 e scendi a 100 Ω: il multimetro avvisa che il pin è sovraccarico.
