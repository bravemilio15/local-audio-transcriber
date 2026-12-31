# Referencias

La indexación en Scopus no se ha verificado. "Preprint" indica que no consta revisión por pares.

| N.º | Referencia | Respalda | Nivel |
|---|---|---|---|
| [1] | H. Dinkel et al., "CED: Consistent Ensemble Distillation for Audio Tagging," IEEE ICASSP, 2024. [doi](https://doi.org/10.1109/ICASSP48485.2024.10446348) | CED-Tiny | Revisado |
| [2] | Y. Zhang et al., "Towards Understanding the Runtime Performance of Rust," IEEE/ACM ASE, 2022. [doi](https://doi.org/10.1145/3551349.3559494) | Rust | Revisado |
| [3] | K. P. Gaffney et al., "SQLite: Past, Present, and Future," Proc. VLDB Endowment, 2022. [enlace](https://www.semanticscholar.org/paper/69ae6ca06a13369a0c020fc2230d26bfd8a440f7) | SQLite | Revisado |
| [4] | R. Ollila, N. Mäkitalo y T. Mikkonen, "Modern Web Frameworks: A Comparison of Rendering Performance," J. Web Eng., 2022. [doi](https://doi.org/10.13052/jwe1540-9589.21311) | Svelte (versión 3) | Revisado |
| [5] | S. Rajanayagam, J. Tümler y S. Twieg, "Reliability of Speech Recognition for Conversational Human–Robot Interaction," Applied Sciences, 2026. [doi](https://doi.org/10.3390/app162211262) | Uso de Silero VAD | Revisado |
| [6] | I. Medennikov et al., "Nemotron 3 Diarization," arXiv, 2026. [enlace](https://arxiv.org/abs/2611.12246). Cifras de la [ficha de NVIDIA](https://huggingface.co/nvidia/Nemotron-3-Diarization) | Nemotron 3 | Preprint |
| [7] | J. Mack et al., "cohere-transcribe-2.0: Robust speech recognition with timestamps," arXiv, 2026. [doi](https://doi.org/10.48550/arxiv.2612.19230) | Cohere Transcribe 2 | Preprint |
| [8] | P. Kosasih W y M. Engel, "Performance Comparison of Tauri and Electron Frameworks," bit-Tech, 2026. [doi](https://doi.org/10.32877/bt.v8i3.3733) | Tauri | Revista |
| [9] | D. Rekesh et al., "Fast Conformer With Linearly Scalable Attention for Efficient Speech Recognition," IEEE ASRU, 2023. [doi](https://doi.org/10.1109/ASRU57964.2023.10389701) | Base de Cohere | Revisado |
| [10] | I. Medennikov et al., "Streaming Sortformer," Interspeech, 2025. [doi](https://doi.org/10.48550/arXiv.2507.18446) | Base de Nemotron 3 | Revisado |
| [11] | G. L. Scoccia y M. Autili, "Web Frameworks for Desktop Apps: an Exploratory Study," ACM/IEEE ESEM, 2020. [doi](https://doi.org/10.1145/3382494.3422171) | Riesgos entre plataformas | Revisado |
| [12] | F. López et al., "Benchmarking Automatic Speech Recognition Tools for Iberian Languages," 2026. [doi](https://doi.org/10.48550/arXiv.2609.36920) | Error en YouTube en español | arXiv; IberSPEECH según Consensus |
| [13] | K. Xu et al., "FireRedASR2S," arXiv, 2026. [enlace](https://arxiv.org/abs/2603.10420) | FireRedVAD | Preprint |
| [14] | R. Nieto et al., "Dialect Bias in Speech Recognition Across 10 Spanish and French Varieties," Interspeech, 2026. [doi](https://doi.org/10.21437/interspeech.2026-458) | Efecto del dialecto; no incluye Ecuador | Revisado |

## Sin artículo encontrado

transcribe.cpp, sherpa-onnx, Symphonia y symphonia-opus. Se apoyan en su documentación:

- [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp)
- [Cohere Transcribe 2 en GGUF](https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf)
- [Nemotron 3 Diarization en GGUF](https://huggingface.co/handy-computer/Nemotron-3-Diarization-gguf)
- [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)
- [symphonia-opus](https://docs.rs/symphonia-opus)
- [Windows: sesiones de audio](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nn-audiopolicy-iaudiosessionmanager2)
- [transcribe.cpp: memoria de Cohere 2](https://github.com/handy-computer/transcribe.cpp/blob/main/docs/models/cohere-v2.md#memory)
- [CED-Tiny](https://huggingface.co/mispeech/ced-tiny)
- [Silero VAD: licencia](https://github.com/snakers4/silero-vad/blob/master/LICENSE)
- [TLA-ts: licencia](https://github.com/aidenybai/tla-ts/blob/main/LICENSE)
- [WASAPI: captura por proceso](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
- [Chrome: tabCapture](https://developer.chrome.com/docs/extensions/reference/api/tabCapture)
- [Chrome: native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging)
- [SQLCipher](https://www.zetetic.net/sqlcipher/)
- [rusqlite](https://github.com/rusqlite/rusqlite)
- [keyring](https://docs.rs/keyring)
- [Tauri: problemas gráficos en Linux](https://v2.tauri.app/develop/debug/linux-graphics/)

## Vacíos de evidencia

- Cohere Transcribe 2 con español espontáneo.
- Nemotron 3 Diarization con español.
- Cualquier modelo con español ecuatoriano.

Solo se resuelven midiendo con audios propios.
