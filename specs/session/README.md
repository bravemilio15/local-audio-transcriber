# Modelo formal de la sesión

`Session.tla` describe el ciclo de una sesión y del motor de IA. El verificador recorre **todos** los órdenes posibles de eventos, incluidas las caídas del motor.

## Qué garantiza

| Propiedad | Significado |
|---|---|
| `OrderOK` | El audio se descarta solo después de guardar su texto |
| `NoLostAudio` | Una sesión completa tiene guardado todo lo capturado |
| `NoUnloadWhileActive` | El motor no se descarga con una sesión activa |
| `FinishingEnds` | Una sesión detenida siempre termina: completa o fallida |

## Resultado

Con 3 bloques de audio y 2 reinicios: 562 estados distintos, sin errores. TLC 1.7.4 y TLA-ts 0.0.37 dan el mismo resultado (31 de diciembre de 2026).

Para comprobar que el modelo detecta fallos se introdujeron dos a propósito, y ambos se encontraron: descargar el motor con una sesión activa y descartar audio antes de guardarlo.

## Cómo ejecutarlo

Con TLC (requiere Java 11 o superior y [`tla2tools.jar`](https://github.com/tlaplus/tlaplus/releases)):

```bash
java -cp tla2tools.jar tlc2.TLC Session.tla
```

Con TLA-ts (requiere Node):

```bash
npx tla Session.tla
```

## Límites

Verifica el diseño, no el código. El código de `application` debe seguir estas transiciones y tener sus propias pruebas. Tampoco cubre disco lleno ni cierre forzado de la app.
