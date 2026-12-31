use sherpa_onnx::{AudioTagging, AudioTaggingConfig, AudioTaggingModelConfig, OfflineZipformerAudioTaggingModelConfig};

use crate::Result;

/// Reconoce música, risas y otros sonidos. Corre en la CPU: es pequeño y no quita memoria a la GPU.
pub struct Sounds(AudioTagging);

impl Sounds {
    pub fn load(model: String, labels: String) -> Result<Self> {
        let config = AudioTaggingConfig {
            model: AudioTaggingModelConfig {
                zipformer: OfflineZipformerAudioTaggingModelConfig { model: Some(model) },
                num_threads: 2,
                ..Default::default()
            },
            labels: Some(labels),
            top_k: 6,
        };
        AudioTagging::create(&config)
            .map(Self)
            .ok_or_else(|| "no se pudo cargar el modelo de sonidos".into())
    }

    pub fn tag(&self, pcm: &[f32]) -> Vec<(String, f32)> {
        let stream = self.0.create_stream();
        stream.accept_waveform(16_000, pcm);
        self.0.compute(&stream, 6).into_iter().map(|e| (e.name, e.prob)).collect()
    }
}
