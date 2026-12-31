# Arquitectura

## Enfoque

Arquitectura hexagonal (puertos y adaptadores). El centro contiene las reglas y no conoce Tauri, CUDA, Windows ni Linux. Las dependencias siempre apuntan hacia el centro.

```text
   QUIÉN LA USA                CENTRO                 LO QUE USA

 Ventana (Tauri) ──┐    ┌──────────────────┐    ┌── WASAPI / PipeWire
 Extensión ────────┼──► │  Casos de uso    │ ◄──┼── Motor de IA
 Línea de comandos ┘    │  ┌────────────┐  │    ├── SQLite
                        │  │  Dominio   │  │    └── Symphonia
                        │  └────────────┘  │
                        └──────────────────┘
```

## Procesos

| Proceso | Función | Vida |
|---|---|---|
| App (Tauri) | Ventana, bandeja, captura, historial | Siempre abierta |
| Motor | Ejecuta los modelos en la GPU | Arranca al elegir fuente; termina tras unos minutos sin uso |
| Puente nativo | Pasa audio de la extensión a la app | Lo inicia el navegador |

El motor va separado para que un fallo de la GPU no cierre la app y para que al terminar devuelva toda la VRAM.

## Carpetas

```text
local-audio-transcriber/
├── crates/
│   ├── domain/                # Sesión, Segmento, Persona, exportación. Sin dependencias externas
│   ├── application/           # Casos de uso y puertos
│   ├── adapters/
│   │   ├── capture-windows/   # WASAPI: apps, micrófono y lista de sesiones
│   │   ├── capture-linux/     # PipeWire (pendiente)
│   │   ├── media-files/       # Symphonia
│   │   ├── storage-sqlite/    # SQLCipher
│   │   ├── audio-store/       # Bloques Opus cifrados
│   │   ├── key-store/         # Clave en el sistema
│   │   ├── model-store/       # Descarga y verificación de modelos
│   │   └── engine-client/     # Habla con el motor
│   ├── protocol/              # Mensajes entre app, motor y puente
│   └── engine/
│       ├── pipeline/          # Orden de los pasos
│       └── models/            # Cohere, Nemotron, Silero, CED
├── apps/
│   ├── desktop/
│   │   ├── src/               # Svelte: sources, live, history, settings
│   │   └── src-tauri/
│   ├── native-host/
│   └── extension/
├── specs/                     # Modelos formales TLA+
├── tests/
│   ├── fixtures/public/       # Audios públicos con licencia
│   └── e2e/
├── benchmarks/                # Comparación de modelos y rendimiento
└── docs/
```

Las carpetas se crean cuando su fase empieza, no antes.

## Reglas de dependencia

1. `domain` no depende de nada del proyecto.
2. `application` depende solo de `domain`.
3. Los adaptadores dependen de `application` y `domain`, nunca entre sí.
4. `apps/desktop` es el único lugar que elige qué adaptador usar.
5. `engine` y la app comparten solo `domain` y `protocol`.

## Puertos

De la app:

| Puerto | Qué pide | Adaptadores |
|---|---|---|
| `AudioSource` | Bloques de audio a 16 kHz mono | App, micrófono, archivo, pestaña; Linux pendiente |
| `SourceCatalog` | Apps que suenan, micrófonos y sus cambios | Windows |
| `TranscriptionEngine` | Audio → segmentos | `engine-client` |
| `TranscriptRepository` | Guardar, leer y buscar | SQLite cifrado |
| `AudioStore` | Escribir, leer y borrar bloques de audio | Archivos Opus cifrados |
| `KeyStore` | Crear, leer y restaurar la clave | Almacén del sistema |
| `ModelStore` | Descargar y verificar modelos | Disco y red |

Del motor: `SpeechToText`, `Diarizer`, `VoiceDetector` y `SoundTagger`.

La exportación a TXT y SRT no es un puerto: es una función pura del dominio.

## Flujo: archivo

1. La interfaz llama a `TranscribirArchivo`.
2. `media-files` convierte el archivo a 16 kHz mono.
3. El motor detecta voz, transcribe, separa personas y marca sonidos.
4. `storage-sqlite` guarda los segmentos.
5. La interfaz recibe solo texto y tiempos; el audio nunca pasa por ella.

## Flujo: captura en vivo

1. Al **elegir** la fuente empieza a cargarse el modelo, no al pulsar "Iniciar".
2. El audio capturado queda en espera si el modelo aún no está listo.
3. Cada bloque de audio se escribe cifrado, se transcribe y se guarda su texto.
4. Al detener, se procesa lo pendiente y se ejecutan personas y sonidos sobre el audio guardado.
5. Al terminar, el audio se borra, salvo que el usuario haya elegido conservarlo.

## Dos pistas: la app y el micrófono

El micrófono se guarda en una pista aparte, nunca mezclado con la app. Así:

- La voz propia se marca como "Tú" sin que el modelo tenga que adivinarla.
- Silenciar el micrófono no toca lo demás: su pista recibe silencio y los tiempos no se desplazan.
- Si se desconecta, la captura de la app sigue y se avisa.

Las dos pistas usan el mismo reloj. Si el micrófono capta los parlantes, la frase repetida se descarta comparando ambas pistas; el método se prueba en la fase 3.

## Estados de una sesión

```text
idle → preparing → recording → finishing → done
            │           └──────────┴──────→ failed
            └→ idle (cancelar)
```

Si el motor se cae, se reinicia y continúa desde el último bloque guardado. Tras agotar los reinicios, la sesión pasa a `failed` y conserva el audio sin transcribir. Este ciclo está modelado y verificado en [`specs/session`](../specs/session/README.md).

## Reglas del motor

- **VAD para dividir, no para borrar.** En audio lejano y con ruido, recortar con Silero subió el error de 50,8 % a 62,0 % [5]. Las partes dudosas se conservan.
- **Unir fragmentos de menos de 4 s** y fijar el idioma en español. Los autores de Cohere advierten errores en clips cortos con idioma automático [7].
- **Preparar la GPU al cargar:** una pasada corta en silencio, para que la primera frase no tarde más.
- **Trabajar en serie:** texto, luego personas, luego sonidos, para no sumar VRAM.
- **Elegir modelo según VRAM libre.** Valores iniciales, por ajustar: más de 4,5 GB, Cohere Q8; menos, el modo ligero; si tampoco cabe, esperar.

## Segundo plano

Al cerrar la ventana se destruye la interfaz y queda solo el proceso de Rust. El motor termina tras unos minutos sin uso.
