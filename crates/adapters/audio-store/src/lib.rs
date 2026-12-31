//! Audio en bloques Opus cifrados.
//!
//! Un archivo por pista. Cada bloque: paquetes (u32), largo (u32), nonce (24 bytes) y
//! texto cifrado. Un bloque a medias por un cierre inesperado se ignora al leer.

mod ogg;

pub use ogg::write_ogg;

use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, Read, Seek, SeekFrom, Write},
    path::PathBuf,
};

use application::{AudioStore, AudioWriter, Error, Result};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, Payload},
};
use domain::{SAMPLE_RATE, Track, ms_to_samples, samples_to_ms};
use opusic_c::{Application, Bitrate, Channels, Decoder, Encoder, SampleRate};

const FRAME: usize = SAMPLE_RATE / 50; // 20 ms
const BLOCK_PACKETS: usize = 500; // 10 s
/// Paquetes previos que el decodificador necesita para sonar bien desde la mitad.
const WARM_UP: usize = 5;
const HEAD: usize = 32;

pub struct EncryptedAudioStore {
    dir: PathBuf,
    key: [u8; 32],
}

impl EncryptedAudioStore {
    pub fn new(dir: PathBuf, master: &[u8; 32]) -> Result<Self> {
        fs::create_dir_all(&dir).map_err(io)?;
        // Clave propia, derivada de la principal: la base de datos usa otra.
        let mut key = [0; 32];
        hkdf::Hkdf::<sha2::Sha256>::new(None, master).expand(b"audio", &mut key).expect("largo válido");
        Ok(Self { dir, key })
    }

    fn path(&self, session: i64, track: Track) -> PathBuf {
        let name = match track {
            Track::Main => "app",
            Track::Mic => "mic",
        };
        self.dir.join(format!("{session}-{name}.audio"))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&self.key.into())
    }

    /// Posición y paquetes de cada bloque completo.
    fn index(&self, session: i64, track: Track) -> Result<Vec<(u64, usize, usize)>> {
        let Ok(file) = File::open(self.path(session, track)) else {
            return Ok(vec![]);
        };
        let size = file.metadata().map_err(io)?.len();
        let mut file = BufReader::new(file);
        let (mut at, mut out) = (0u64, vec![]);
        while at + HEAD as u64 <= size {
            let mut head = [0; 8];
            file.read_exact(&mut head).map_err(io)?;
            let packets = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(head[4..].try_into().unwrap()) as usize;
            if at + (HEAD + len) as u64 > size {
                break;
            }
            out.push((at, packets, len));
            at += (HEAD + len) as u64;
            file.seek_relative((HEAD - 8 + len) as i64).map_err(io)?;
        }
        Ok(out)
    }
}

/// Ata cada bloque a su sesión, pista y posición: no se pueden mover ni mezclar.
fn context(session: i64, track: Track, block: usize, packets: usize) -> Vec<u8> {
    format!("{session}/{track:?}/{block}/{packets}").into_bytes()
}

fn io(e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::StorageFull {
        Error::DiskFull
    } else {
        Error::Storage(e.to_string())
    }
}
fn opus(e: opusic_c::ErrorCode) -> Error {
    Error::Audio(format!("Opus: {e:?}"))
}

struct Writer {
    file: File,
    cipher: XChaCha20Poly1305,
    encoder: Encoder,
    session: i64,
    track: Track,
    block: usize,
    pending: Vec<f32>,
    packets: Vec<u8>,
    count: usize,
}

impl AudioWriter for Writer {
    fn write(&mut self, pcm: &[f32]) -> Result<()> {
        self.pending.extend_from_slice(pcm);
        let mut buffer = [0u8; 1500];
        let whole = self.pending.len() / FRAME * FRAME;
        for i in (0..whole).step_by(FRAME) {
            let n = self.encoder.encode_float_to_slice(&self.pending[i..i + FRAME], &mut buffer).map_err(opus)?;
            self.packets.extend((n as u16).to_le_bytes());
            self.packets.extend(&buffer[..n]);
            self.count += 1;
            if self.count == BLOCK_PACKETS {
                self.flush()?;
            }
        }
        self.pending.drain(..whole);
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.count == 0 {
            return Ok(());
        }
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).map_err(|e| Error::Other(e.to_string()))?;
        let aad = context(self.session, self.track, self.block, self.count);
        let sealed = self
            .cipher
            .encrypt(&nonce.into(), Payload { msg: &self.packets, aad: &aad })
            .map_err(|_| Error::Storage("no se pudo cifrar".into()))?;
        let mut out = Vec::with_capacity(HEAD + sealed.len());
        out.extend((self.count as u32).to_le_bytes());
        out.extend((sealed.len() as u32).to_le_bytes());
        out.extend(nonce);
        out.extend(sealed);
        self.file.write_all(&out).map_err(io)?;
        self.packets.clear();
        self.count = 0;
        self.block += 1;
        Ok(())
    }
}

impl AudioStore for EncryptedAudioStore {
    fn writer(&self, session: i64, track: Track) -> Result<Box<dyn AudioWriter>> {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(self.path(session, track))
            .map_err(io)?;
        let mut encoder = Encoder::new(Channels::Mono, SampleRate::Hz16000, Application::Voip).map_err(opus)?;
        encoder.set_bitrate(Bitrate::Value(24_000)).map_err(opus)?;
        Ok(Box::new(Writer {
            file,
            cipher: self.cipher(),
            encoder,
            session,
            track,
            block: 0,
            pending: vec![],
            packets: vec![],
            count: 0,
        }))
    }

    fn read(&self, session: i64, track: Track, from_ms: u64, len_ms: u64) -> Result<Vec<f32>> {
        let index = self.index(session, track)?;
        let start = ms_to_samples(from_ms);
        let end = start + ms_to_samples(len_ms);
        let (first, last) = (start / FRAME, end.div_ceil(FRAME));
        let begin = first.saturating_sub(WARM_UP);
        if index.is_empty() {
            return Ok(vec![]);
        }
        let mut file = File::open(self.path(session, track)).map_err(io)?;
        let mut decoder = Decoder::new(Channels::Mono, SampleRate::Hz16000).map_err(opus)?;
        let cipher = self.cipher();
        let mut out = Vec::with_capacity((last - first) * FRAME);
        let mut at = 0; // número del primer paquete del bloque
        let mut frame = [0.0f32; FRAME];
        for (block, &(offset, packets, len)) in index.iter().enumerate() {
            if at >= last {
                break;
            }
            if at + packets > begin {
                file.seek(SeekFrom::Start(offset + 8)).map_err(io)?;
                let mut nonce = [0u8; 24];
                file.read_exact(&mut nonce).map_err(io)?;
                let mut sealed = vec![0; len];
                file.read_exact(&mut sealed).map_err(io)?;
                let aad = context(session, track, block, packets);
                let data = cipher
                    .decrypt(&nonce.into(), Payload { msg: &sealed, aad: &aad })
                    .map_err(|_| Error::Storage("el audio está dañado o la clave no es la suya".into()))?;
                let mut rest = &data[..];
                for number in at..at + packets {
                    let size = u16::from_le_bytes([rest[0], rest[1]]) as usize;
                    let packet = &rest[2..2 + size];
                    rest = &rest[2 + size..];
                    if number < begin || number >= last {
                        continue;
                    }
                    let n = decoder.decode_float_to_slice(packet, &mut frame, false).map_err(opus)?;
                    if number >= first {
                        out.extend(&frame[..n]);
                    }
                }
            }
            at += packets;
        }
        let skip = (start - first * FRAME).min(out.len());
        out.drain(..skip);
        out.truncate(end - start);
        Ok(out)
    }

    fn duration_ms(&self, session: i64, track: Track) -> Result<u64> {
        Ok(samples_to_ms(self.index(session, track)?.iter().map(|b| b.1 * FRAME).sum()))
    }

    fn delete(&self, session: i64) -> Result<()> {
        for track in [Track::Main, Track::Mic] {
            match fs::remove_file(self.path(session, track)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                _ => {}
            }
        }
        Ok(())
    }

    fn size_bytes(&self) -> u64 {
        fs::read_dir(&self.dir)
            .map(|d| d.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum())
            .unwrap_or(0)
    }

    fn free_bytes(&self) -> u64 {
        fs4::available_space(&self.dir).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(seconds: usize) -> Vec<f32> {
        (0..seconds * SAMPLE_RATE)
            .map(|i| 0.4 * (i as f32 * 0.09).sin() * (1.0 + (i as f32 * 0.0007).sin()) / 2.0)
            .collect()
    }
    fn likeness(a: &[f32], b: &[f32]) -> f32 {
        // Opus retrasa unos milisegundos: se busca el mejor encaje.
        (0..200)
            .map(|d| {
                let n = b.len() - 200;
                let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
                dot(&a[..n], &b[d..d + n]) / (dot(&a[..n], &a[..n]) * dot(&b[d..d + n], &b[d..d + n])).sqrt()
            })
            .fold(0.0, f32::max)
    }
    fn store() -> (tempfile::TempDir, EncryptedAudioStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = EncryptedAudioStore::new(dir.path().into(), &[1; 32]).unwrap();
        (dir, s)
    }

    #[test]
    fn guarda_y_lee_cualquier_tramo() {
        let (_dir, s) = store();
        let pcm = voice(37);
        let mut w = s.writer(5, Track::Main).unwrap();
        for (i, b) in pcm.chunks(1234).enumerate() {
            w.write(b).unwrap();
            if i % 70 == 0 {
                w.flush().unwrap();
            }
        }
        w.flush().unwrap();
        assert_eq!(s.duration_ms(5, Track::Main).unwrap(), 37_000);
        for (from, len) in [(0, 2000), (9_990, 1500), (20_013, 12_000), (35_000, 2000)] {
            let got = s.read(5, Track::Main, from, len).unwrap();
            assert_eq!(got.len(), ms_to_samples(len), "{from}");
            let want = &pcm[ms_to_samples(from)..ms_to_samples(from + len)];
            assert!(likeness(want, &got) > 0.95, "tramo {from}: {}", likeness(want, &got));
        }
        assert_eq!(s.read(5, Track::Main, 36_000, 5000).unwrap().len(), SAMPLE_RATE);
        assert!(s.read(5, Track::Mic, 0, 1000).unwrap().is_empty());
        let per_hour = s.size_bytes() as f64 * 3600.0 / 37.0 / 1e6;
        assert!(per_hour < 14.0, "{per_hour} MB por hora");
    }

    #[test]
    fn descarga_un_ogg_que_dura_y_suena_igual() {
        use application::AudioSource as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.ogg");
        for ms in [2_345, 25_000] {
            let mut pcm = voice(25);
            pcm.truncate(ms_to_samples(ms));
            let piece = |from, len| Ok(pcm[ms_to_samples(from)..ms_to_samples(from + len)].to_vec());
            write_ogg(&mut File::create(&path).unwrap(), ms, piece).unwrap();
            let mut file = media_files::FileSource::open(&path).unwrap();
            let mut got = vec![];
            loop {
                match file.next().unwrap() {
                    application::Block::Audio(pcm) => got.extend(pcm),
                    application::Block::Idle => {}
                    application::Block::End => break,
                }
            }
            assert!(got.len().abs_diff(pcm.len()) < SAMPLE_RATE / 20, "{} frente a {}", got.len(), pcm.len());
            got.resize(pcm.len(), 0.0);
            assert!(likeness(&pcm, &got) > 0.95, "{}", likeness(&pcm, &got));
        }
    }

    #[test]
    fn sin_la_clave_no_se_lee_y_no_queda_nada_reconocible() {
        let (dir, s) = store();
        let mut w = s.writer(1, Track::Main).unwrap();
        w.write(&voice(3)).unwrap();
        w.flush().unwrap();
        let other = EncryptedAudioStore::new(dir.path().into(), &[2; 32]).unwrap();
        assert!(other.read(1, Track::Main, 0, 1000).is_err());
        // Cambiarle el nombre a otra sesión tampoco sirve.
        fs::rename(s.path(1, Track::Main), s.path(2, Track::Main)).unwrap();
        assert!(s.read(2, Track::Main, 0, 1000).is_err());
    }

    #[test]
    fn un_bloque_a_medias_no_estorba() {
        let (_dir, s) = store();
        let mut w = s.writer(1, Track::Main).unwrap();
        w.write(&voice(25)).unwrap();
        w.flush().unwrap();
        let f = OpenOptions::new().write(true).open(s.path(1, Track::Main)).unwrap();
        f.set_len(f.metadata().unwrap().len() - 10).unwrap();
        assert_eq!(s.duration_ms(1, Track::Main).unwrap(), 20_000);
        assert_eq!(s.read(1, Track::Main, 19_000, 5000).unwrap().len(), SAMPLE_RATE);
        s.delete(1).unwrap();
        s.delete(1).unwrap();
        assert_eq!(s.size_bytes(), 0);
    }
}
