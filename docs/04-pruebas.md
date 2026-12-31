# Pruebas

## Tipos

| Tipo | Qué comprueba | Herramienta | Fase |
|---|---|---|---|
| Unitarias (TDD) | Reglas: unir frases, tiempos, SRT | cargo-nextest | 1 |
| Propiedades | Casos generados al azar | proptest | 1 |
| Integración | Archivos reales, app ↔ motor, SQLite | Rust | 1 |
| Calidad de IA | Palabras y personas correctas | `benchmarks/` | 1 |
| Rendimiento | Velocidad, RAM y VRAM | criterion, `nvidia-smi` | 1 |
| Modelo formal | Todos los órdenes posibles de eventos | TLA+ (TLC), TLA-ts | 1 |
| Contrato | Que cada adaptador cumpla su puerto | Rust | 2 |
| Instantáneas | Que TXT y SRT no cambien solos | insta | 2 |
| Interfaz | Componentes y pantallas | Vitest | 2 |
| Fallos | Motor caído, sin VRAM, archivo dañado, micrófono desconectado o bloqueado | Rust | 2 |
| Extremo a extremo | La app real | tauri-driver en Linux, pywinauto en Windows | 2 |
| Cifrado | Archivos ilegibles sin la clave; recuperación con el código | Rust | 2 |
| Resistencia | 4 horas seguidas; 12 antes de cada versión | Script propio | 3 |
| Extensión | Tomar una pestaña entre tres | Playwright | 6 |
| Fuzzing | Audios malformados | cargo-fuzz | 7 |
| Mutación | Si las pruebas detectan errores | cargo-mutants | 7 |
| Seguridad | Dependencias vulnerables | cargo-audit, `npm audit` | 1 |

### Lo que ya existe

| Prueba | Dónde |
|---|---|
| Unitarias y propiedades | Dentro de cada paquete de `crates/` |
| Sesión completa con motor que se cae, micrófono desconectado y PC suspendida | `crates/application/src/tests.rs` |
| Interfaz: agrupar y ordenar el texto | `apps/desktop/src/lib/text.test.ts` |
| Extremo a extremo, con motor de mentira y con la app instalada | [`tests/e2e`](../tests/e2e/README.md) |

Lo demás de la tabla está planeado. Las pruebas usan `cargo test`, no cargo-nextest.

## TDD

- **Sí:** `domain`, `application`, `protocol` y exportación. Primero la prueba que falla y luego el código.
- **No al inicio:** captura de audio y GPU. Primero un prototipo y después sus pruebas.

## Verificación formal

- **Diseño:** `specs/` contiene modelos TLA+ que se revisan con TLC, el verificador oficial.
- **TypeScript:** [TLA-ts](https://github.com/aidenybai/tla-ts) convierte TypeScript en un modelo TLA+ y revisa cada estado alcanzable. Se usará en la lógica de estados de la interfaz y de la extensión (conectar, capturar, reconectar), no en pantallas ni estilos.
- **Límites:** es un proyecto de investigación en versión 0.0.x, busca solo dentro de rangos acotados y pasar no equivale a estar libre de errores. Su licencia es MIT con condiciones añadidas (ver [02-stack.md](02-stack.md)). Se usaría solo en desarrollo, nunca dentro de la app.

## Calidad de IA

| Grupo | Contenido | Dónde vive |
|---|---|---|
| Público | Español de FLEURS (CC BY 4.0) y charlas y entrevistas de Wikimedia Commons (CC BY-SA) | Se descargan; lista en [`benchmarks/fase0`](../benchmarks/fase0/README.md) |
| Privado | WhatsApp, YouTube, juego, varias personas, música | Solo en la PC del autor |

Se mide:

- **WER:** porcentaje de palabras erradas.
- **DER:** error al separar personas.
- **Texto inventado** en silencio y música.
- **Segundos de proceso por minuto de audio.**

Los videos de YouTube no se descargan: sus condiciones no lo permiten. Se prueban reproduciéndolos y capturando su sonido, que es justo lo que hará la app.

Los audios privados requieren permiso de quienes hablan y nunca se suben. La referencia se corrige a mano y todos los modelos usan la misma normalización de texto.

**Regla:** un cambio que suba el WER más de 1 punto no se acepta.

**Elección de modelo:** Cohere Q8 contra Qwen3-ASR 1.7B con unos 10 audios. Si Qwen3 se equivoca claramente menos, reemplaza a Cohere; si empatan, se queda Cohere.

## Metas

| Medida | Límite |
|---|---|
| Abrir la ventana | 1 s |
| RAM en segundo plano | 50 MB |
| VRAM al transcribir | 4 GB |
| Aumento de RAM en 4 horas | 5 % |
| Duración de las pruebas rápidas | 1 min |
| Cobertura de `domain` | 90 % |

Son valores iniciales; se ajustan con mediciones reales.

## Cuándo corre cada una

| Momento | Pruebas |
|---|---|
| Cada commit | Formato, clippy, unitarias y propiedades |
| Cada PR | Lo anterior, integración, interfaz, contrato y TLA+, en Windows; en Ubuntu, además, la captura, la bolita y la app completa |
| Antes de cada versión, en la PC con GPU | Calidad, rendimiento, resistencia y captura real |
| Semanal | Mutación y fuzzing |

Los servidores gratuitos de GitHub Actions no tienen GPU, por eso esa parte corre en local.
