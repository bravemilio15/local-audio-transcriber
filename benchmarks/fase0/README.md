# Fase 0

Comprueba en una PC con Windows, antes de escribir la app, que lo elegido funciona:

| Pregunta | Qué se mide |
|---|---|
| ¿Cabe el modelo? | Memoria de GPU que suma cada modelo |
| ¿Es rápido? | Segundos de audio por segundo de proceso, en frases y en una charla de 20 minutos |
| ¿Se equivoca poco? | Porcentaje de palabras erradas (WER) en español |
| ¿Inventa texto? | Lo que escribe cuando solo hay ruido |
| ¿Separa personas? | Cuántas detecta en una entrevista y en una mezcla de ocho voces |
| ¿Ve Discord y Chrome? | Apps con audio y micrófonos que muestra Windows |

No envía nada. Descarga modelos y audios de prueba, y solo escucha una aplicación si se usa `vivo`.

## Uso

Requiere Python 3.10 o posterior (`winget install Python.Python.3.12`). En PowerShell, desde esta carpeta:

```powershell
# Rápido y sin descargas: abre antes Discord y un video
powershell -ExecutionPolicy Bypass -File .\fase0.ps1 --solo-equipo

# Completo: descarga unos 3,5 GB la primera vez
powershell -ExecutionPolicy Bypass -File .\fase0.ps1
```

| Opción | Para qué |
|---|---|
| `--modelos cohere nano qwen` | Sumar Qwen3-ASR a la comparación (2,2 GB más) |
| `--motor cuda` | Medir con CUDA; sin esta opción, el motor elige |
| `--motor cpu` | Simular un equipo sin GPU |
| `--frases 150` | Más frases, resultado más confiable |

Conviene ejecutarlo dos veces: con el juego cerrado y con el juego abierto. Los resultados quedan en `resultados/`, en `.md` y `.json`. Si se corta una descarga, al repetir continúa donde quedó.

## En vivo

Escucha una sola aplicación y muestra el texto, por ejemplo un directo en Edge con un juego abierto:

```powershell
powershell -ExecutionPolicy Bypass -File .\fase0.ps1 vivo --app msedge
powershell -ExecutionPolicy Bypass -File .\fase0.ps1 vivo --app msedge --segundos 120 --modelos nano cohere
```

El audio se descarta al terminar; con `--guardar` queda en `datos/`. El texto queda en `resultados/`. Ninguna de las dos carpetas se sube al repositorio.

## Audios

Se descargan de su origen; no se incluyen en el repositorio.

| Nombre | Contenido | Autor | Licencia |
|---|---|---|---|
| FLEURS `es_419`, dev | Frases leídas, español latinoamericano, con texto de referencia | Google | CC BY 4.0 |
| `entrevista` | Entrevista de 3 min 33 s | Francesc Fort | CC BY-SA 3.0 |
| `charla-dos` | Charla de 21 min, dos ponentes anunciados | Congreso esLibre | CC BY-SA 4.0 |
| `charla-una` | Charla de 20 min | Congreso esLibre | CC BY-SA 4.0 |
| `noise`, `nemotron3-diar-8spk-mix` | Ruido y mezcla de ocho voces | Muestras de transcribe.cpp | Ver su [README](https://github.com/handy-computer/transcribe.cpp/blob/main/samples/README.md) |

## Límites

- FLEURS es lectura limpia. Un WER bajo aquí no garantiza lo mismo en una llamada.
- Las charlas son sobre todo de España. Falta español ecuatoriano: hay que sumar audios propios, con permiso de quienes hablan.
- FLEURS escribe algunos números con cifras y el modelo puede escribirlos con letras. Cuenta como error aunque se entienda igual.
- La memoria es la diferencia total de la GPU: otro programa que la use a la vez altera el dato.

## Pruebas del script

```powershell
.\.venv\Scripts\python -m pip install pytest
.\.venv\Scripts\python -m pytest
```
