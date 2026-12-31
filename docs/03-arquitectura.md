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
│   │   ├── capture-linux/     # PipeWire: apps, micrófono y sus nombres
│   │   ├── media-files/       # Symphonia
│   │   ├── storage-sqlite/    # SQLCipher
│   │   ├── audio-store/       # Bloques Opus cifrados
│   │   ├── key-store/         # Clave en el sistema
│   │   ├── model-store/       # Descarga y verificación de modelos
│   │   └── engine-client/     # Habla con el motor
│   ├── protocol/              # Mensajes entre app, motor y puente
│   └── engine/                # Proceso aparte: voz, personas y sonidos
├── apps/
│   ├── desktop/
│   │   ├── src/               # Svelte: screens, parts, lib
│   │   └── src-tauri/         # Ventana, bandeja y unión de las piezas
│   ├── cli/                   # Transcribir un archivo desde la terminal
│   ├── native-host/           # Puente con el navegador
│   └── extension/
├── specs/                     # Modelos formales TLA+
├── tests/
│   └── fixtures/public/       # Audios de prueba
├── benchmarks/                # Comparación de modelos y rendimiento
└── docs/
```

Las carpetas se crean cuando su fase empieza, no antes.

## Reglas de dependencia

1. `domain` no depende de nada del proyecto.
2. `application` depende solo de `domain`.
3. Los adaptadores dependen de `application` y `domain`, nunca entre sí.
4. `apps/desktop` es el único lugar que elige qué adaptador usar.
5. `engine` y la app comparten solo `protocol`.

## Puertos

De la app:

| Puerto | Qué pide | Adaptadores |
|---|---|---|
| `AudioSource` | Bloques de audio a 16 kHz mono | App, micrófono, archivo, pestaña |
| `SourceCatalog` | Apps que suenan, micrófonos y sus cambios | Windows y Linux |
| `TranscriptionEngine` | Audio → segmentos | `engine-client` |
| `TranscriptRepository` | Guardar, leer y buscar | SQLite cifrado |
| `AudioStore` | Escribir, leer y borrar bloques de audio | Archivos Opus cifrados |
| `KeyStore` | Crear, leer y restaurar la clave | Almacén del sistema |
| `ModelStore` | Descargar y verificar modelos | Disco y red |

El motor es un solo puerto: transcribir, separar personas y reconocer sonidos.

La exportación a TXT y SRT no es un puerto: es una función pura del dominio.

## Flujo: archivo

1. La interfaz llama a `TranscribirArchivo`.
2. `media-files` convierte el archivo a 16 kHz mono.
3. El motor transcribe, separa personas y marca sonidos.
4. `storage-sqlite` guarda los segmentos.
5. La interfaz recibe solo texto y tiempos. La excepción es un audio pegado que no existe como archivo.

Los audios que llegan de fuera (Abrir con, clic derecho, soltar, pegar) entran en una fila en memoria y se abren al recibirlos, porque WhatsApp entrega copias temporales. La fila avanza cuando termina la sesión en curso; uno que no se puede leer se informa y no detiene a los demás. El instalador registra la app solo para el usuario y sin cambiar los programas predeterminados ([`installer.nsh`](../apps/desktop/src-tauri/installer.nsh)).

## Flujo: captura en vivo

1. Al **elegir** la fuente empieza a cargarse el modelo, no al pulsar "Iniciar".
2. El audio capturado queda en espera si el modelo aún no está listo.
3. Cada bloque de audio se escribe cifrado, se transcribe y se guarda su texto.
4. Al detener, se procesa lo pendiente y se ejecutan personas y sonidos sobre el audio guardado.
5. Al terminar, el audio se conserva cifrado 30 días, o lo que elija el usuario.

WhatsApp y otras apps suenan desde un proceso de Edge (WebView2) que Windows no incluye al capturar la app: entrega silencio, sin error. Por eso se compara lo capturado con el medidor de volumen de la app y, si hace falta, se pasa al proceso que suena.

## Volver a escuchar

La ventana pide el audio y el video por partes, con el esquema propio `sonido:` ([`listen.rs`](../apps/desktop/src-tauri/src/listen.rs)). Solo nombra la transcripción; la ruta del archivo sale del historial cifrado, así que desde la página no se puede leer otro archivo. El audio guardado se descifra al pedirlo y se entrega como un WAV, sin escribirlo en disco. El video se reproduce desde el original.

En Linux la ventana no reproduce desde un esquema propio: allí el audio llega por tramos de 20 segundos y no hay video.

## Bolita flotante

Son dos ventanas de la misma app: la bolita, que nunca toma el teclado, y el panel, que se crea al acercar el cursor y se descarta al minuto de cerrarlo. [`ball.rs`](../apps/desktop/src-tauri/src/ball.rs) mueve la bolita, decide cuándo se pega a la pared o se desprende, y deja pasar los clics fuera de su círculo. La página ([`Drop.svelte`](../apps/desktop/src/floating/Drop.svelte)) solo dibuja: en reposo, unas once veces por segundo; pegada a la pared, nada.

Los logos se piden a Windows por programa ([`logo.rs`](../crates/adapters/capture-windows/src/logo.rs)); no se incluye ninguno en el repositorio.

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
- **Trozos de 4 a 25 s**, cortados en las pausas, y con el idioma fijo en español. Los autores de Cohere advierten errores en clips cortos con idioma automático [7].
- **Preparar la GPU al cargar:** una pasada corta en silencio, para que la primera frase no tarde más.
- **Trabajar en serie:** texto, luego personas, luego sonidos, para no sumar VRAM.
- **Elegir modelo según VRAM libre.** Con 3,5 GB libres o más, Cohere Q8, que midió un máximo de 2,9 GB; con menos, el modo ligero. Un modelo ya cargado no se cambia a mitad de camino.
- **Personas de corrido.** El audio completo pasa por una sola sesión del modelo, así que "Persona 1" es la misma de principio a fin.

## Segundo plano

Al cerrar la ventana se destruye la interfaz y queda solo el proceso de Rust. El motor termina tras unos minutos sin uso.
