# Stack

## Resumen

| Parte | Elección | Plan B |
|---|---|---|
| Núcleo, captura y motor | Rust | — |
| App de escritorio | Tauri 2 | Slint |
| Interfaz | Svelte 5, TypeScript, Tailwind CSS | — |
| Motor de inferencia | transcribe.cpp 0.6, con Vulkan | sherpa-onnx |
| Voz a texto | Cohere Transcribe 2, Q8 | Qwen3-ASR 1.7B |
| Voz a texto, modo ligero | Cohere Transcribe 2 Nano | Whisper large-v3 INT8 |
| Personas | Nemotron 3 Diarization, Q8 | Streaming Sortformer v2.1 |
| Dividir el audio en vivo | Pausas por nivel de sonido, código propio | Silero VAD v6.2, incluido en transcribe.cpp |
| Música y sonidos | Zipformer small de icefall | CED-Tiny |
| Ejecución de sonidos | sherpa-onnx | — |
| Audio por app, Windows | WASAPI process loopback | — |
| Lista de apps que suenan | Sesiones de audio de Windows (`IAudioSessionManager2`) | — |
| Micrófono | WASAPI, en una pista aparte | — |
| Audio por app y micrófono, Linux | Protocolo de PulseAudio, que PipeWire atiende (`libpulse-binding`) | API propia de PipeWire |
| Bolita en Wayland | `gtk-layer-shell`, abierta al usarla | XWayland |
| Lectura de archivos | Symphonia, con libopus para las notas de voz | FFmpeg, si está instalado |
| Historial | SQLite con búsqueda de texto, cifrado con SQLCipher | — |
| Audio guardado | Opus cifrado con XChaCha20-Poly1305 | AES-256-GCM |
| Clave de cifrado | Almacén de credenciales del sistema (`keyring`) | — |
| Extensión | JavaScript sin dependencias, Manifest V3, `tabCapture` | — |
| Puente con la extensión | Native messaging | — |
| Instaladores | `.exe` y `.deb` | AppImage |

## Modelos

| Modelo | Archivo | Función | Licencia |
|---|---|---|---|
| Cohere Transcribe 2 Q8 | 2,35 GB | Voz a texto | Apache 2.0 |
| Cohere Transcribe 2 Nano Q8 | 528 MB | Modo ligero | Apache 2.0 |
| Nemotron 3 Diarization Q8 | 109 MB | Quién habla | OpenMDW 1.1 |
| Zipformer small, etiquetado | 27 MB (ONNX) | Sonidos | Apache 2.0 |

## Mediciones

Hechas el 31 de diciembre de 2026 con [`benchmarks/fase0`](../benchmarks/fase0/README.md): RTX 5070 Laptop de 8 GB, Windows 11, Vulkan, con Genshin Impact abierto.

| | Cohere Q8 | Nano Q8 |
|---|---|---|
| Error en 60 frases leídas de FLEURS `es_419` | 2,31 % | 3,54 % |
| Charla de 19,7 min | 27,2 s (43x) | 11,1 s (106x) |
| VRAM añadida, máximo | 2,9 GB | 0,9 GB |
| Carga y preparación | 3,1 s | 0,8 s |
| Texto inventado en un audio de solo ruido | Ninguno | Ninguno |

| Personas (Nemotron) | Detectadas | Observación |
|---|---|---|
| Entrevista | 2 | |
| Mezcla de ocho voces | 8 | |
| Charla de dos ponentes | 4 | Dos suman casi todo el tiempo; las otras hablan 25 s y 1 s |

- La VRAM es la diferencia total de la GPU, así que incluye lo que varíe el juego.
- Parte de los errores son diferencias de escritura (`Michele` y `Michelle`). Son pocas frases y de lectura limpia.
- En dos minutos de un directo real, con jerga mexicana y habla rápida, ambos dieron un texto comprensible y Cohere resolvió mejor varias frases dudosas. No hay porcentaje, porque no existe un texto de referencia.
- La primera transcripción tras instalar fue mucho más lenta (6x), probablemente por la preparación de la GPU. La app debe hacerla al cargar el modelo.
- No se midió el efecto en los FPS del juego ni el acierto de la separación de personas (DER).

## Licencias

Revisadas el 31 de diciembre de 2026 en los repositorios y fichas de cada proyecto. El código de la app es MIT.

| Componente | Licencia | Qué implica |
|---|---|---|
| transcribe.cpp | MIT | Incluir su aviso |
| Cohere Transcribe 2, Qwen3-ASR, sherpa-onnx | Apache 2.0 | Incluir licencia y avisos |
| Nemotron 3 Diarization | OpenMDW 1.1 | Incluir licencia y avisos de origen |
| Zipformer small, etiquetado de audio (k2-fsa) | Apache 2.0 | Incluir licencia y avisos |
| CED, código en GitHub (`RicherMans/CED`) | **GPL 3.0** | Descartado: obligaría a publicar la app como GPL |
| Symphonia | MPL 2.0 | Se usa sin cambios; indicar dónde está su código |
| TLA-ts | MIT modificada | Prohíbe venderlo y usarlo para entrenar o evaluar modelos de IA. No es código abierto en sentido estricto. Solo como herramienta de desarrollo; TLC cubre lo esencial sin esa condición |

La app muestra estos avisos en Ajustes, desde [`THIRD-PARTY.md`](../THIRD-PARTY.md).

## Por qué cada elección

**Cohere Transcribe 2.** Menor error en español entre los modelos abiertos comparables en FLEURS: 2,06 % frente a 2,53 % de Whisper large-v3 y 2,73 % de Qwen3-ASR 1.7B [7]. Da el tiempo de cada palabra, necesario para asignar texto a personas. Las cifras son del fabricante y de lectura limpia: **no hay pruebas independientes con español espontáneo**. Por eso el modelo es intercambiable y Qwen3-ASR 1.7B compite en las pruebas: tuvo 10,0 % de error en videos de YouTube en español, frente a 15,7 % de Whisper [12].

**Vulkan.** Funciona con NVIDIA, AMD e Intel y no obliga a repartir las librerías de CUDA. En la fase 0 transcribió 43 veces más rápido que el audio con el modelo grande, suficiente para la app, así que CUDA no se midió. El motor queda detrás de un puerto: cambiarlo no afecta al resto.

**Sin NVIDIA.** Se usa Nano por Vulkan y, si no hay GPU útil, por CPU, donde necesita menos de 1 GB de RAM.

**Nemotron 3 Diarization.** Frente a Sortformer v2.1 admite 8 personas en lugar de 4, pesa menos (109 MB contra 139 MB) y baja el error de 19,1 % a 12,7 % en DIHARD III [6]. Con 2 personas quedan casi empatados. Sin resultados separados para español.

**Dividir por pausas, sin un modelo.** Solo hace falta saber dónde cortar, no qué borrar. El nivel de sonido basta, ahorra un modelo y funciona con música de fondo, donde corta en el punto más bajo. Silero queda como alternativa si los cortes resultan malos.

**Zipformer small.** Reemplaza a CED-Tiny [1], cuya conversión lista para usar salía de código GPL. En 13 sonidos de muestra ambos acertaron casi lo mismo y Zipformer fue más claro en risas y llanto. Es más pesado (27 MB contra 6 MB) y corre en la CPU.

**Rust.** Sin recolector de basura y con seguridad de memoria. Un estudio lo midió 1,77 veces más lento que C en promedio por sus verificaciones [2]; aquí no es relevante porque el trabajo pesado corre en la GPU.

**Tauri 2 + Svelte.** Permite una interfaz cuidada con un instalador pequeño. Svelte fue en general el más rápido frente a React, Vue y Angular en un estudio con la versión 3 [4].

**SQLite.** Archivo único, búsqueda de texto incluida y amplio uso [3]. redb y Turso se descartaron: el primero no busca texto y el segundo está en beta y suma unos 16 MB.

**SQLCipher.** Cifra el archivo completo, incluido el índice de búsqueda, sin cambiar las consultas. Su fabricante estima entre 5 y 15 % de sobrecarga; falta medirla aquí. Detalles en [07-privacidad.md](07-privacidad.md).

**PulseAudio en vez de la API de PipeWire.** Escuchar una sola app es una opción del propio protocolo, funciona con los dos servidores y no exige compilar contra una versión de PipeWire.

**gtk-layer-shell.** En Wayland una ventana normal no elige su lugar ni se queda encima de las demás; una capa sí. La tienen COSMIC, KDE y Sway. En GNOME, que no la ofrece, la app corre sobre XWayland.

**Symphonia.** Evita incluir FFmpeg. Para Opus se usa libopus, la implementación de referencia, porque symphonia-opus es muy reciente.

## Descartado

| Opción | Motivo |
|---|---|
| Blood | Pre-alfa, Windows experimental |
| Rattle | Vista previa sin mantenimiento, solo Linux x86-64 |
| Electron | Instalador mucho más grande |
| Python en la app | Complica el instalador; se usa solo en `benchmarks/` |
| WebSocket local para la extensión | Abre un puerto; el puente nativo no |
| k6 | Es para carga de servidores y aquí no hay ninguno |

## Riesgo de la interfaz en Linux

En Linux con NVIDIA, WebKitGTK puede mostrar la ventana en blanco. El arreglo conocido (`WEBKIT_DISABLE_DMABUF_RENDERER=1`) puede volverla más lenta. Falta probarlo con una NVIDIA real; si no va fluida, se evalúa Slint. Slint, a su vez, no acepta archivos arrastrados en Wayland.

Los números entre corchetes remiten a [06-referencias.md](06-referencias.md).
