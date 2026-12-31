# Visión y requisitos

## Problema

Pasar a texto el audio de una fuente concreta (una app, una pestaña o un archivo) sin mezclarla con lo demás que suena en la PC y sin subir nada a internet.

## Para quién

Principalmente para su autor. Se construye de modo que cualquier persona pueda instalarla y usarla, por eso el código es abierto (MIT) y no asume una configuración particular.

## Requisitos funcionales

| ID | Requisito |
|---|---|
| RF-01 | Transcribir archivos de audio y video: `.ogg`/`.opus` (WhatsApp), `.mp3`, `.m4a`, `.wav`, `.flac`, `.mp4` |
| RF-02 | Capturar el audio de una sola aplicación |
| RF-03 | Capturar el audio de una sola pestaña del navegador (Chrome, Edge, Brave) |
| RF-04 | Transcribir en español; el idioma se fija de forma explícita |
| RF-05 | Mostrar el texto por bloques mientras se captura |
| RF-06 | Separar a las personas que hablan (hasta 8) y permitir ponerles nombre |
| RF-07 | Marcar música y otros sonidos |
| RF-08 | Editar, buscar y guardar el historial de transcripciones |
| RF-09 | Descargar el texto en TXT y SRT, el audio en OGG y el video original |
| RF-10 | Seguir en segundo plano desde la bandeja del sistema |
| RF-11 | Descargar los modelos en el primer uso y verificar su integridad |
| RF-12 | Guardar, si el usuario quiere, el audio escuchado y volver a oírlo desde el texto |
| RF-13 | Incluir el micrófono (de la PC o externo), elegir cuál y silenciarlo durante la captura |
| RF-14 | Detectar sola las apps que suenan (Discord, Chrome, juegos) y mostrarlas |
| RF-15 | Avisar cuando algo necesite atención, con una salida clara |

## Requisitos no funcionales

| ID | Requisito |
|---|---|
| RNF-01 | El audio y el texto no salen del equipo |
| RNF-02 | Una caída del motor de IA no cierra la app ni pierde audio pendiente |
| RNF-03 | En segundo plano y sin uso, no se ocupa VRAM |
| RNF-04 | La app funciona en Windows 11 y en Ubuntu/Pop!_OS 24.04 con PipeWire |
| RNF-05 | El texto y el audio guardados están cifrados y solo se leen dentro de la app |
| RNF-06 | Una sesión o un archivo puede durar horas (meta: 12) sin que crezca la RAM |
| RNF-07 | Funciona sin tarjeta NVIDIA, con el modelo ligero y un aviso de que será más lento |

## Metas de rendimiento (por medir)

| Medida | Meta |
|---|---|
| Abrir la ventana | < 1 s |
| RAM en segundo plano | < 50 MB |
| VRAM en segundo plano | 0 |
| VRAM al transcribir | < 4 GB |
| Texto tras cada frase | 1 a 3 s |

## Fuera de alcance

- Página web o servicio en la nube.
- Identificar qué canción suena.
- Traducir a otro idioma.
- Subtítulos flotantes sobre juegos.
- Transcripción palabra por palabra en tiempo real: el modelo elegido no la ofrece de forma nativa.
- Firefox: requiere otra solución para capturar una pestaña.

## Límites conocidos

- **Pestañas:** Chrome exige que la persona active la extensión con un clic en esa pestaña. La app no puede empezar a capturarla por su cuenta. La alternativa sin extensión es capturar todo Chrome.
- **Discord:** su audio trae a los demás, no la voz propia; para eso está el micrófono. Las notificaciones llegan mezcladas con las voces.
- **Eco:** sin audífonos, el micrófono capta también los parlantes y puede repetir frases. La app lo avisa.
- **Voces mezcladas:** aislar una app no aísla la voz. Si un juego mezcla música y diálogo, el modelo recibe ambos.
- **Atajo global en COSMIC:** el escritorio todavía no ofrece esa función a las apps. La alternativa es crear el atajo en los ajustes de COSMIC y que ejecute un comando de la app.
- **Precisión:** la salida necesita revisión humana. No es una transcripción oficial.

## Equipo de referencia

RTX 5070 Laptop con 8 GB de VRAM (8151 MiB). Medición del 30 de diciembre de 2026: 2322 MiB ocupados, unos 5,7 GB libres. La lectura se tomó una sola vez, así que hay que repetirla en plena partida.
