# Hoja de ruta

## Fase 0: comprobar los riesgos

Se ejecuta con [`benchmarks/fase0`](../benchmarks/fase0/README.md).

Pruebas pequeñas y desechables. Si alguna falla, se cambia el stack antes de construir.

- [x] transcribe.cpp funciona en Windows con Vulkan
- [x] Cohere Q8 usa menos de 4 GB de VRAM: 2,9 GB
- [x] Windows muestra qué apps suenan y los micrófonos conectados (probado con Edge, Genshin Impact y Steam)
- [x] Se captura una sola app mientras otra suena (Edge con un juego abierto)
- [ ] Discord aparece y se captura durante una llamada
- [x] SQLCipher compila en Windows y la búsqueda de texto funciona cifrada
- [x] Se leen archivos Ogg Opus, el formato de las notas de voz de WhatsApp
- [ ] Se lee una nota de voz real de WhatsApp
- [x] El motor se puede empaquetar en un instalador: 19 MB, sin los modelos

## Fases

El código de las fases 1 a 7 está escrito. Una fase se da por terminada cuando cumple su criterio en la PC del autor.

| Fase | Entrega | Lista cuando |
|---|---|---|
| 1. Motor | Archivo → texto por línea de comandos | Transcribe audios propios con Cohere y con Nano |
| 2. App básica | Ventana, abrir archivo, historial cifrado, exportar | Un audio de WhatsApp termina en un SRT |
| 3. Captura por app y micrófono | Windows y Linux | Se transcribe una app con otra sonando, y una llamada con la voz propia aparte |
| 4. Personas y sonidos | Nombres editables y marcas `[música]` | DER medido con audio propio |
| 5. Segundo plano | Bandeja, inicio automático, atajos | Se cumplen las metas de RAM y VRAM |
| 6. Extensión | Una pestaña entre varias | Con 3 videos sonando se captura solo 1 |
| 7. Instalador | `.exe` | Se instala en un equipo limpio |
| 8. Linux | Captura con PipeWire, bolita en Wayland y `.deb` | Funciona igual que en Windows |

## Comprobado sin la PC del autor

En las máquinas Windows de GitHub, que no tienen GPU ni sonido, el 31 de diciembre de 2026:

- El instalador se instala, la app abre y transcribe bien una frase real en español con el modelo ligero.
- El texto se guarda y se vuelve a leer; la app sigue en segundo plano y se reabre.
- La clave se guarda en el almacén de credenciales de Windows.
- El puente de la extensión, solo en Linux y con mensajes simulados.

## Falta probar en la PC del autor

- [ ] Instalar y descargar los modelos
- [ ] Capturar Edge con un juego abierto, y Discord en una llamada
- [ ] Micrófono: incluirlo, silenciarlo y desconectarlo
- [ ] Una nota de voz real de WhatsApp
- [ ] La extensión, con varias pestañas sonando
- [ ] Una sesión de más de una hora: memoria y numeración de las personas
- [ ] Liberación de la GPU a los pocos segundos de terminar
- [ ] Bandeja y arranque con Windows

En Pop!_OS, además:

- [ ] Que la ventana no salga en blanco con NVIDIA
- [ ] La bolita en COSMIC, con dos pantallas de distinta escala
- [ ] Que el motor elija la NVIDIA y no la Intel

Falta en Linux: velocidad y video al volver a escuchar, y ocultar la bolita al compartir pantalla.

## Riesgos

| Riesgo | Efecto | Respuesta |
|---|---|---|
| Ventana en blanco con NVIDIA en Linux | Interfaz inutilizable | Probar en la PC del autor; Slint |
| Español espontáneo peor que en las tablas | Texto poco útil | Probar con audios propios en fase 1; Qwen3-ASR como reemplazo |
| Librerías muy nuevas | Cambios o errores | Fijar versiones y aislarlas en adaptadores |
| Windows avisa por falta de firma | Desconfianza al instalar | Documentarlo; evaluar firma digital |

## Decisiones tomadas

| Decisión | Resultado |
|---|---|
| Licencia del código | MIT |
| Motor de inferencia | transcribe.cpp con Vulkan, reemplazable por ser un adaptador |
| Modelos de voz | Cohere Transcribe 2 Q8 como principal y Nano Q8 como ligero |
| Plataforma inicial | Windows 11; Linux desde diciembre de 2026 |
| Cifrado del historial | Sí, texto y audio |
| Conservar el audio | Sí, cifrado, 30 días por defecto |
| Colores y tema | Hueso y carbón, acento azul; sigue a Windows |
| Micrófono | Opcional, apagado al inicio, con silenciar y elección de dispositivo |
| Equipos sin NVIDIA | Compatibles, con el modelo ligero y un aviso |
| Grabar a otras personas | Recordatorio de pedir permiso antes de la primera captura |
| Actualizaciones | La app avisa; el usuario decide cuándo instalar |
| Extensión | Instalación manual al inicio |
| Licencias de terceros | Revisadas; ver [02-stack.md](02-stack.md) |
| Ícono y animación | Página con voz; esfera fluida |

## Decisiones pendientes

| Decisión | Se necesita antes de |
|---|---|
| Nombre comercial de la app | Fase 7 |

## Reglas de trabajo

- Una rama y un PR por cambio; `main` siempre funciona.
- Mensajes de commit breves y centrados en el cambio.
- Una fase no empieza hasta cumplir el criterio de la anterior.
