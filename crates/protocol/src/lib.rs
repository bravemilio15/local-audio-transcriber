//! Mensajes entre la app, el motor y el puente del navegador.
//!
//! Cada mensaje es: largo del JSON (u32), largo del audio en bytes (u32), JSON y audio
//! (`f32`, mono a 16 kHz). Los números van en little-endian.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Ningún mensaje legítimo pasa de esto; evita reservar memoria sin límite.
const MAX_JSON: u32 = 16 << 20;
const MAX_AUDIO: u32 = 256 << 20;

/// Nombre del canal local entre la app y el puente del navegador.
pub const BRIDGE_CHANNEL: &str = "local-audio-transcriber-bridge";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Devices,
    LoadVoice {
        path: String,
    },
    /// Lleva audio.
    Transcribe,
    LoadSpeakers {
        path: String,
    },
    /// Lleva audio.
    FeedSpeakers,
    FinishSpeakers,
    LoadSounds {
        model: String,
        labels: String,
    },
    /// Lleva audio.
    TagSounds,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Response {
    Ok,
    Devices { devices: Vec<Device> },
    Words { words: Vec<Word> },
    Turns { turns: Vec<Turn> },
    Tags { tags: Vec<(String, f32)> },
    Error { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub kind: String,
    pub discrete: bool,
    pub memory_total: u64,
    pub memory_free: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub start_ms: u64,
    pub end_ms: u64,
    pub speaker: u8,
}

/// Lo que el puente del navegador le manda a la app. `Audio` lleva audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FromBrowser {
    Start { title: String },
    Audio,
    Stop,
}

/// Lo que la app le responde al navegador.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ToBrowser {
    Accepted,
    Rejected { reason: String },
    Stop,
}

pub fn write<T: Serialize>(out: &mut impl Write, message: &T, audio: &[f32]) -> io::Result<()> {
    let json = serde_json::to_vec(message)?;
    out.write_all(&(json.len() as u32).to_le_bytes())?;
    out.write_all(&((audio.len() * 4) as u32).to_le_bytes())?;
    out.write_all(&json)?;
    let bytes: Vec<u8> = audio.iter().flat_map(|v| v.to_le_bytes()).collect();
    out.write_all(&bytes)?;
    out.flush()
}

pub fn read<T: DeserializeOwned>(input: &mut impl Read) -> io::Result<(T, Vec<f32>)> {
    let mut head = [0; 8];
    input.read_exact(&mut head)?;
    let json_len = u32::from_le_bytes(head[..4].try_into().unwrap());
    let audio_len = u32::from_le_bytes(head[4..].try_into().unwrap());
    if json_len > MAX_JSON || audio_len > MAX_AUDIO || !audio_len.is_multiple_of(4) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "mensaje con un tamaño no válido"));
    }
    let mut json = vec![0; json_len as usize];
    input.read_exact(&mut json)?;
    let mut bytes = vec![0; audio_len as usize];
    input.read_exact(&mut bytes)?;
    let audio = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    Ok((serde_json::from_slice(&json)?, audio))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let mut buf = Vec::new();
        write(&mut buf, &Request::Transcribe, &[0.5, -1.0]).unwrap();
        write(
            &mut buf,
            &Request::LoadVoice {
                path: "C:\\ñandú.gguf".into()
            },
            &[],
        )
        .unwrap();
        let mut input = &buf[..];
        assert_eq!(read::<Request>(&mut input).unwrap(), (Request::Transcribe, vec![0.5, -1.0]));
        assert_eq!(
            read::<Request>(&mut input).unwrap().0,
            Request::LoadVoice {
                path: "C:\\ñandú.gguf".into()
            }
        );
        assert_eq!(read::<Request>(&mut input).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn rechaza_tamanos_absurdos() {
        let data = [0xff; 16];
        assert_eq!(read::<Request>(&mut &data[..]).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
