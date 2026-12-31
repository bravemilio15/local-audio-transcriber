//! Lee audios y videos, por partes, y los entrega en mono a 16 kHz.

use std::{
    fs::File,
    io::{Cursor, ErrorKind},
    path::Path,
};

use application::{AudioSource, Block, Error, Result};
use domain::SAMPLE_RATE;
use rubato::{Fft, FixedSync, Indexing, Resampler, audioadapter_buffers::direct::InterleavedSlice};
use symphonia::core::{
    codecs::{
        audio::{AudioDecoder, AudioDecoderOptions},
        registry::CodecRegistry,
    },
    errors::Error as MediaError,
    formats::{FormatReader, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream},
};

/// Lo que muestra el selector de archivos.
pub const EXTENSIONS: &[&str] = &["ogg", "opus", "oga", "mp3", "m4a", "aac", "wav", "flac", "mp4", "mov", "mkv", "webm"];

const CHUNK: usize = 1024;
/// Errores seguidos que se toleran antes de darlo por dañado.
const MAX_BAD_PACKETS: u32 = 200;

pub struct FileSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    total_ms: Option<u64>,
    rate: usize,
    resampler: Option<Fft<f32>>,
    pending: Vec<f32>,
    skip: usize,
    bad: u32,
    heard: bool,
    interleaved: Vec<f32>,
    ended: bool,
}

fn audio(e: impl std::fmt::Display) -> Error {
    Error::Audio(e.to_string())
}

impl FileSource {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|e| match e.kind() {
            ErrorKind::NotFound => Error::Audio("el archivo ya no está en esa carpeta".into()),
            ErrorKind::PermissionDenied => Error::Audio("el sistema no permite abrir ese archivo".into()),
            _ => audio(e),
        })?;
        Self::read(Box::new(file), path)
    }

    /// Un audio que llegó sin archivo, como el que se pega. No se escribe en el disco.
    pub fn from_bytes(bytes: Vec<u8>, name: &str) -> Result<Self> {
        Self::read(Box::new(Cursor::new(bytes)), Path::new(name))
    }

    fn read(media: Box<dyn MediaSource>, name: &Path) -> Result<Self> {
        let mut hint = Hint::new();
        if let Some(e) = name.extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let stream = MediaSourceStream::new(media, Default::default());
        let format = symphonia::default::get_probe()
            .probe(&hint, stream, Default::default(), Default::default())
            .map_err(|_| Error::Audio("no reconozco este tipo de archivo".into()))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| Error::Audio("el archivo no tiene sonido".into()))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| Error::Audio("no reconozco el sonido de este archivo".into()))?;

        let mut codecs = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut codecs);
        codecs.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>(); // las notas de voz de WhatsApp
        let decoder = codecs
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|_| Error::Audio("no puedo leer el sonido de este archivo".into()))?;

        let total_ms = match (track.num_frames, params.sample_rate) {
            (Some(n), Some(rate)) if rate > 0 => Some(n * 1000 / rate as u64),
            _ => None,
        };
        let track = track.id;
        Ok(Self {
            format,
            decoder,
            track,
            total_ms,
            rate: 0,
            resampler: None,
            pending: vec![],
            skip: 0,
            bad: 0,
            heard: false,
            interleaved: vec![],
            ended: false,
        })
    }

    /// Siguiente trozo decodificado, en mono y a la frecuencia del archivo.
    fn decode(&mut self) -> Result<Option<Vec<f32>>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) | Err(MediaError::ResetRequired) => return Ok(None),
                // Un archivo cortado: se usa lo que hay.
                Err(MediaError::IoError(e)) if self.heard && e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(e) => return Err(audio(e)),
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buffer) => {
                    let (rate, channels) = (buffer.spec().rate() as usize, buffer.spec().channels().count().max(1));
                    if buffer.frames() == 0 {
                        continue;
                    }
                    buffer.copy_to_vec_interleaved(&mut self.interleaved);
                    self.bad = 0;
                    self.heard = true;
                    self.set_rate(rate)?;
                    // Promedio de los canales: sumarlos saturaría.
                    return Ok(Some(
                        self.interleaved
                            .chunks_exact(channels)
                            .map(|c| c.iter().sum::<f32>() / channels as f32)
                            .collect(),
                    ));
                }
                Err(MediaError::DecodeError(_) | MediaError::IoError(_)) if self.bad < MAX_BAD_PACKETS => self.bad += 1,
                Err(e) => return Err(audio(e)),
            }
        }
    }

    fn set_rate(&mut self, rate: usize) -> Result<()> {
        if self.rate != rate {
            self.rate = rate;
            self.pending.clear();
            self.resampler = None;
            if rate != SAMPLE_RATE {
                let r = Fft::new(rate, SAMPLE_RATE, CHUNK, 1, FixedSync::Input).map_err(audio)?;
                self.skip = r.output_delay();
                self.resampler = Some(r);
            }
        }
        Ok(())
    }

    fn resample(&mut self, pcm: Vec<f32>, last: bool) -> Result<Vec<f32>> {
        let Some(r) = &mut self.resampler else {
            return Ok(pcm);
        };
        self.pending.extend(pcm);
        let mut out = Vec::new();
        let mut run = |chunk: &[f32], partial: Option<usize>| -> Result<()> {
            let input = InterleavedSlice::new(chunk, 1, chunk.len()).map_err(audio)?;
            let indexing = Indexing {
                input_offset: 0,
                output_offset: 0,
                partial_len: partial,
                active_channels_mask: None,
            };
            let data = r.process(&input, Some(&indexing)).map_err(audio)?.take_data();
            let skip = self.skip.min(data.len());
            self.skip -= skip;
            out.extend(&data[skip..]);
            Ok(())
        };
        let whole = self.pending.len() / CHUNK * CHUNK;
        for chunk in self.pending[..whole].chunks(CHUNK) {
            run(chunk, None)?;
        }
        self.pending.drain(..whole);
        if last && !self.pending.is_empty() {
            let n = self.pending.len();
            self.pending.resize(CHUNK, 0.0);
            run(&self.pending, Some(n))?;
            self.pending.clear();
        }
        Ok(out)
    }
}

impl AudioSource for FileSource {
    fn next(&mut self) -> Result<Block> {
        if self.ended {
            return Ok(Block::End);
        }
        // Junta cerca de un cuarto de segundo, para no repartir migajas.
        let mut out = Vec::new();
        while out.len() < SAMPLE_RATE / 4 {
            match self.decode()? {
                Some(pcm) => out.extend(self.resample(pcm, false)?),
                None => {
                    self.ended = true;
                    out.extend(self.resample(vec![], true)?);
                    if !self.heard {
                        return Err(Error::Audio("el archivo no tiene sonido".into()));
                    }
                    break;
                }
            }
        }
        Ok(Block::Audio(out))
    }

    fn live(&self) -> bool {
        false
    }

    fn total_ms(&self) -> Option<u64> {
        self.total_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tres segundos: 440 Hz a la izquierda y 440 Hz a la derecha, amplitud 0,5.
    fn read(name: &str) -> (Vec<f32>, Option<u64>) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/public").join(name);
        let mut f = FileSource::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut out = vec![];
        while let Block::Audio(a) = f.next().unwrap_or_else(|e| panic!("{name}: {e}")) {
            out.extend(a);
        }
        (out, f.total_ms())
    }

    #[test]
    fn lee_un_audio_pegado() {
        let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/public/tono.ogg")).unwrap();
        let mut f = FileSource::from_bytes(bytes, "").unwrap();
        assert!(matches!(f.next().unwrap(), Block::Audio(a) if !a.is_empty()));
        assert!(FileSource::from_bytes(b"hola".to_vec(), "nota.txt").is_err());
    }

    #[test]
    fn lee_todos_los_formatos() {
        for ext in ["ogg", "mp3", "m4a", "wav", "flac", "mp4", "webm"] {
            let (pcm, total) = read(&format!("tono.{ext}"));
            let seconds = pcm.len() as f32 / SAMPLE_RATE as f32;
            assert!((2.9..3.2).contains(&seconds), "{ext}: {seconds} s");
            let middle = &pcm[SAMPLE_RATE..2 * SAMPLE_RATE];
            let crossings = middle.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            assert!((438..=442).contains(&crossings), "{ext}: {crossings} Hz");
            let peak = middle.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.4..0.6).contains(&peak), "{ext}: volumen {peak}");
            assert!(total.is_none_or(|t| (2900..3200).contains(&t)), "{ext}: {total:?}");
        }
    }

    #[test]
    fn explica_lo_que_no_puede_leer() {
        let dir = std::env::temp_dir().join("transcriptor-prueba.mp3");
        std::fs::write(&dir, b"esto no es audio").unwrap();
        assert!(matches!(FileSource::open(&dir), Err(Error::Audio(_))));
        assert!(matches!(FileSource::open(Path::new("/no/existe.ogg")), Err(Error::Audio(_))));
    }
}
