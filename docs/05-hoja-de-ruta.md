# Hoja de ruta

## Fase 0: comprobar los riesgos

Pruebas pequeñas y desechables. Si alguna falla, se cambia el stack antes de construir.

- [ ] transcribe.cpp compila con CUDA en Windows y en Linux
- [ ] Cohere Q8 usa menos de 4 GB de VRAM
- [ ] Una ventana de Tauri va fluida en Pop!_OS con NVIDIA
- [ ] symphonia-opus lee notas de voz reales de WhatsApp
- [ ] El motor se puede empaquetar en un instalador

## Fases

| Fase | Entrega | Lista cuando |
|---|---|---|
| 1. Motor | Archivo → texto por línea de comandos | Cohere y Qwen3 comparados con audios propios |
| 2. App básica | Ventana, abrir archivo, historial, exportar | Un audio de WhatsApp termina en un SRT |
| 3. Captura por app | Windows y luego Linux | Se transcribe una app con otra sonando |
| 4. Personas y sonidos | Nombres editables y marcas `[música]` | DER medido con audio propio |
| 5. Segundo plano | Bandeja, inicio automático, atajos | Se cumplen las metas de RAM y VRAM |
| 6. Extensión | Una pestaña entre varias | Con 3 videos sonando se captura solo 1 |
| 7. Instaladores | `.exe` y `.deb` | Se instala en un equipo limpio |

## Riesgos

| Riesgo | Efecto | Respuesta |
|---|---|---|
| Empaquetar CUDA | Instalador enorme o que no arranca | Probar en fase 0; Vulkan o CPU como alternativa |
| Ventana en blanco con NVIDIA en Linux | Interfaz inutilizable | Probar en fase 0; Slint |
| Español espontáneo peor que en las tablas | Texto poco útil | Comparar modelos en fase 1 |
| Librerías muy nuevas | Cambios o errores | Fijar versiones y aislarlas en adaptadores |
| Windows avisa por falta de firma | Desconfianza al instalar | Documentarlo; evaluar firma digital |

## Decisiones pendientes

| Decisión | Se necesita antes de |
|---|---|
| Licencia del código | Aceptar aportes o publicar una versión |
| Equipos sin NVIDIA: Vulkan, CPU o no compatibles | Fase 1 |
| Aviso de consentimiento al grabar a otras personas | Fase 3 |
| Cuánto tiempo se guarda el audio y si se cifra el historial | Fase 2 |
| Diseño visual: pantallas, colores e ícono | Fase 2 |
| Nombre comercial de la app | Fase 7 |
| Actualizaciones: manuales o automáticas | Fase 7 |
| Extensión: Chrome Web Store o instalación manual | Fase 6 |
| Confirmar licencias de Silero, CED-Tiny y TLA-ts | Fase 1 |

## Reglas de trabajo

- Una rama y un PR por cambio; `main` siempre funciona.
- Mensajes de commit breves y centrados en el cambio.
- Una fase no empieza hasta cumplir el criterio de la anterior.
