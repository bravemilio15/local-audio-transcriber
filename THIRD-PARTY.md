# Avisos de terceros

Transcriptor local es software libre con licencia MIT. Usa el trabajo de otras personas, cada uno con su licencia. Los textos completos están en [`licencias`](licencias) y dentro de la app, en Ajustes.

## Modelos

Se descargan en el primer uso desde Hugging Face; no van dentro del instalador.

| Modelo | Autor | Licencia |
|---|---|---|
| Cohere Transcribe 2 y Cohere Transcribe 2 Nano | Cohere; conversión GGUF de handy-computer | Apache 2.0 |
| Nemotron 3 Diarization | NVIDIA; conversión GGUF de handy-computer | OpenMDW 1.1 |
| Zipformer small, etiquetado de audio | k2-fsa (icefall) | Apache 2.0 |

## Programas y librerías principales

| Componente | Licencia |
|---|---|
| transcribe.cpp y ggml | MIT |
| sherpa-onnx | Apache 2.0 |
| ONNX Runtime | MIT |
| Tauri | MIT o Apache 2.0 |
| Svelte | MIT |
| SQLite | Dominio público |
| SQLCipher, Zetetic LLC | BSD de 3 cláusulas |
| OpenSSL | Apache 2.0 |
| Symphonia | MPL 2.0 |
| Opus, Xiph.Org y otros | BSD de 3 cláusulas |
| RustCrypto (XChaCha20-Poly1305, HKDF, SHA-2) | MIT o Apache 2.0 |
| wasapi, libpulse-binding, gtk-rs, rubato, interprocess, keyring, ureq | MIT, Apache 2.0 o ambas |

Symphonia se usa sin cambios; su código está en https://github.com/pdeljanov/Symphonia.

## Tipografía

Atkinson Hyperlegible Next, Braille Institute of America: SIL Open Font License 1.1.

## Datos de las pruebas

Los audios de `tests/fixtures/public` son tonos generados para este proyecto.
