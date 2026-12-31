# Stack

## Resumen

| Parte | Elección | Plan B |
|---|---|---|
| Núcleo, captura y motor | Rust | — |
| App de escritorio | Tauri 2 | Slint |
| Interfaz | Svelte 5, TypeScript, Tailwind CSS | — |
| Motor de inferencia | transcribe.cpp con CUDA | sherpa-onnx |
| Voz a texto | Cohere Transcribe 2, Q8 | Qwen3-ASR 1.7B |
| Voz a texto, modo ligero | Cohere Transcribe 2 Nano | Whisper large-v3 INT8 |
| Personas | Nemotron 3 Diarization, Q8 | Streaming Sortformer v2.1 |
| Voz y silencio | Silero VAD v6 | FireRedVAD |
| Música y sonidos | CED-Tiny | YAMNet |
| Ejecución de VAD y sonidos | sherpa-onnx | — |
| Audio por app, Windows | WASAPI process loopback | — |
| Audio por app, Linux (pendiente) | PipeWire | — |
| Lectura de archivos | Symphonia + symphonia-opus | FFmpeg, si está instalado |
| Historial | SQLite con búsqueda de texto, cifrado con SQLCipher | — |
| Audio guardado | Opus cifrado con XChaCha20-Poly1305 | AES-256-GCM |
| Clave de cifrado | Almacén de credenciales del sistema (`keyring`) | — |
| Extensión | TypeScript, Manifest V3, `tabCapture` | — |
| Puente con la extensión | Native messaging | — |
| Instaladores | `.exe`; `.deb` pendiente | AppImage |

## Modelos

| Modelo | Archivo | Función | Licencia |
|---|---|---|---|
| Cohere Transcribe 2 Q8 | 2,35 GB | Voz a texto | Apache 2.0 |
| Cohere Transcribe 2 Nano | ~0,9 GB sin comprimir | Modo ligero | Apache 2.0 |
| Nemotron 3 Diarization Q8 | 109 MB | Quién habla | OpenMDW 1.1 |
| CED-Tiny | 5,5 M de parámetros | Sonidos | Por confirmar |
| Silero VAD v6 | Pocos MB | Voz y silencio | Por confirmar |

La VRAM de Cohere Q8 se **estima** en 3 a 4 GB; falta medirla.

## Por qué cada elección

**Cohere Transcribe 2.** Menor error en español entre los modelos abiertos comparables en FLEURS: 2,06 % frente a 2,53 % de Whisper large-v3 y 2,73 % de Qwen3-ASR 1.7B [7]. Da el tiempo de cada palabra, necesario para asignar texto a personas. Las cifras son del fabricante y de lectura limpia: **no hay pruebas independientes con español espontáneo**. Por eso el modelo es intercambiable y Qwen3-ASR 1.7B compite en las pruebas: tuvo 10,0 % de error en videos de YouTube en español, frente a 15,7 % de Whisper [12].

**Nemotron 3 Diarization.** Frente a Sortformer v2.1 admite 8 personas en lugar de 4, pesa menos (109 MB contra 139 MB) y baja el error de 19,1 % a 12,7 % en DIHARD III [6]. Con 2 personas quedan casi empatados. Sin resultados separados para español.

**Silero VAD v6.** No hay un ganador claro. FireRedVAD reporta mejor F1 (97,6 % contra 96,0 %), medido por sus autores con lectura limpia [13]. Se comparan ambos con audio propio.

**CED-Tiny.** 48,1 mAP en AudioSet con 5,5 M de parámetros [1].

**Rust.** Sin recolector de basura y con seguridad de memoria. Un estudio lo midió 1,77 veces más lento que C en promedio por sus verificaciones [2]; aquí no es relevante porque el trabajo pesado corre en la GPU.

**Tauri 2 + Svelte.** Permite una interfaz cuidada con un instalador pequeño. Svelte fue en general el más rápido frente a React, Vue y Angular en un estudio con la versión 3 [4].

**SQLite.** Archivo único, búsqueda de texto incluida y amplio uso [3]. redb y Turso se descartaron: el primero no busca texto y el segundo está en beta y suma unos 16 MB.

**SQLCipher.** Cifra el archivo completo, incluido el índice de búsqueda, sin cambiar las consultas. Su fabricante estima entre 5 y 15 % de sobrecarga; falta medirla aquí. Detalles en [07-privacidad.md](07-privacidad.md).

**Symphonia.** Rust puro; evita incluir FFmpeg. symphonia-opus es muy reciente: hay que probarlo con notas de voz reales.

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

En Linux con NVIDIA, WebKitGTK puede mostrar la ventana en blanco. El arreglo conocido (`WEBKIT_DISABLE_DMABUF_RENDERER=1`) puede volverla más lenta. Se prueba cuando se retome Linux; si no va fluida, se evalúa Slint. Posponerlo tiene un costo: cambiar de interfaz con la app ya hecha obliga a rehacer las pantallas. Slint, a su vez, no acepta archivos arrastrados en Wayland.

Los números entre corchetes remiten a [06-referencias.md](06-referencias.md).
