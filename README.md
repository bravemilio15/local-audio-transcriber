# Transcriptor local

Pasa a texto lo que suena en tu PC, en español y sin subir nada a internet.

- Escucha **una sola app** (Discord, el navegador, un reproductor) aunque suene otra cosa a la vez.
- Escucha **una sola pestaña**, con la extensión para Edge, Chrome o Brave.
- Lee notas de voz de WhatsApp, audios y videos de hasta varias horas, uno o varios seguidos.
- Separa hasta ocho personas, incluye tu micrófono aparte y marca música y otros sonidos.
- Guarda el historial cifrado, con búsqueda, correcciones y exportación a TXT y SRT.
- Vuelve a escuchar desde cualquier palabra, y ve el video si vino de uno.

Estado: primera versión, en pruebas. Funciona en Windows 11 y en Ubuntu 24.04, Pop!_OS 24.04 o más nuevos.

## Instalar

En Windows:

1. Descarga el instalador desde [Releases](https://github.com/bravemilio15/local-audio-transcriber/releases).
2. Windows puede mostrar un aviso porque el programa no está firmado: **Más información**, **Ejecutar de todas formas**.
3. La primera vez, la app descarga los modelos (0,7 GB, o 3 GB con tarjeta gráfica dedicada). Después funciona sin internet.

En Linux, descarga el `.deb` y ábrelo con la tienda de aplicaciones, o desde una terminal:

```bash
sudo apt install ./Transcriptor-local.deb
```

Va mejor con una tarjeta gráfica de 6 GB o más. Sin ella usa un modelo más ligero.

## La bolita

Queda sobre las demás ventanas para grabar sin abrir la app: un clic, eliges qué escuchar y **Grabar**. Sus ondas siguen la voz mientras graba; otro clic pausa o termina. Viene apagada: la app la sugiere al terminar la primera transcripción.

Arrástrala a donde quieras o suéltale un audio. Si la lanzas contra un lado de la pantalla, se queda pegada y se aclara; un clic o un jalón la despegan. Con el **clic derecho** se minimiza, se oculta o se apaga. En **Ajustes** se elige si se ve siempre, solo al grabar o nunca, y si sale al compartir pantalla. No se ve sobre juegos en pantalla completa exclusiva.

En Linux siempre sale al compartir pantalla, y al llevarla a otro monitor aparece ahí al soltarla.

## Enviarle un audio

- **Abrir con**, desde WhatsApp, Telegram, el Explorador o cualquier app que tenga esa opción.
- Clic derecho en el archivo, **Transcribir**. En Windows 11 está en **Mostrar más opciones**, igual que **Enviar a**.
- Copiar el audio y pegarlo en la ventana con Ctrl+V.
- Arrastrarlo a la ventana, o elegirlo desde ella.

En Linux, el clic derecho ofrece **Abrir con**.

Si hay algo en marcha, los audios esperan su turno. El programa con el que ya abres tu música no cambia.

En Linux todavía no se puede cambiar la velocidad al volver a escuchar, ni ver el video.

## Privacidad

El audio y el texto no salen del equipo. La app se conecta a internet solo para descargar los modelos y para preguntar a GitHub si hay una versión nueva. Detalles en [docs/07-privacidad.md](docs/07-privacidad.md).

Antes de transcribir a otras personas, avísales y pide su permiso.

## Desarrollar

Requiere Rust, Node 22 y CMake. En Windows, también Visual Studio Build Tools y, para la GPU, el [SDK de Vulkan](https://vulkan.lunarg.com/). En Linux, los paquetes que instala [`ci.yml`](.github/workflows/ci.yml).

```powershell
cargo test                                          # reglas, historial, audio y captura
cargo build --release -p engine -p transcriber-cli  # motor sin GPU y línea de comandos

cd apps/desktop
npm ci
npm run dev                                         # interfaz con datos de ejemplo, en el navegador
```

Los instaladores se arman en GitHub: [`installer.yml`](.github/workflows/installer.yml).

| Documento | Contenido |
|---|---|
| [Visión](docs/01-vision-y-requisitos.md) | Qué hace y qué no |
| [Stack](docs/02-stack.md) | Qué se usa, por qué y mediciones |
| [Arquitectura](docs/03-arquitectura.md) | Procesos, carpetas y puertos |
| [Pruebas](docs/04-pruebas.md) | Qué se comprueba y cómo |
| [Hoja de ruta](docs/05-hoja-de-ruta.md) | Lo hecho y lo pendiente |

## Licencia

[MIT](LICENSE). Los modelos y las librerías tienen las suyas: [THIRD-PARTY.md](THIRD-PARTY.md).
