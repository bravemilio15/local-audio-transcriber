//! Pasa el audio de la extensión del navegador a la app.
//!
//! El navegador habla por la entrada y salida estándar: largo (u32) y un JSON.

use std::{
    io::{self, Read, Write},
    process::Command,
    sync::Arc,
    time::Duration,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use interprocess::local_socket::{GenericNamespaced, Stream, prelude::*};
use protocol::{BRIDGE_CHANNEL, FromBrowser, ToBrowser};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Incoming {
    Start {
        title: String,
    },
    /// PCM de 16 bits, mono a 16 kHz, en base64.
    Audio {
        data: String,
    },
    Stop,
}

fn read_browser(input: &mut impl Read) -> io::Result<Incoming> {
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_ne_bytes(len);
    if len > 4 << 20 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut json = vec![0; len as usize];
    input.read_exact(&mut json)?;
    Ok(serde_json::from_slice(&json)?)
}

fn write_browser(output: &mut impl Write, message: &ToBrowser) -> io::Result<()> {
    let json = serde_json::to_vec(message)?;
    output.write_all(&(json.len() as u32).to_ne_bytes())?;
    output.write_all(&json)?;
    output.flush()
}

fn decode(data: &str) -> Vec<f32> {
    let bytes = BASE64_STANDARD.decode(data).unwrap_or_default();
    bytes.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32768.0).collect()
}

/// Se conecta a la app y, si está cerrada, la abre en segundo plano.
fn connect() -> io::Result<Stream> {
    let name = || BRIDGE_CHANNEL.to_ns_name::<GenericNamespaced>();
    if let Ok(s) = Stream::connect(name()?) {
        return Ok(s);
    }
    let app = std::env::current_exe()?.with_file_name(format!("transcriptor-local{}", std::env::consts::EXE_SUFFIX));
    Command::new(app).arg("--segundo-plano").spawn()?;
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(200));
        if let Ok(s) = Stream::connect(name()?) {
            return Ok(s);
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn main() -> io::Result<()> {
    let stream = match connect() {
        Ok(s) => s,
        Err(_) => {
            return write_browser(
                &mut io::stdout(),
                &ToBrowser::Rejected {
                    reason: "Abre Transcriptor local y vuelve a intentarlo.".into(),
                },
            );
        }
    };
    let stream = Arc::new(stream);
    let receive = stream.clone();
    std::thread::spawn(move || {
        while let Ok((message, _)) = protocol::read::<ToBrowser>(&mut &*receive) {
            if write_browser(&mut io::stdout(), &message).is_err() {
                break;
            }
        }
        std::process::exit(0); // la app se cerró
    });
    let mut input = io::stdin().lock();
    // Al cerrar la pestaña o el navegador, la entrada termina.
    while let Ok(message) = read_browser(&mut input) {
        let (message, pcm) = match message {
            Incoming::Start { title } => (FromBrowser::Start { title }, vec![]),
            Incoming::Audio { data } => (FromBrowser::Audio, decode(&data)),
            Incoming::Stop => (FromBrowser::Stop, vec![]),
        };
        if protocol::write(&mut &*stream, &message, &pcm).is_err() {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entiende_a_la_extension() {
        let json = r#"{"type":"audio","data":"AAAAQACA"}"#;
        let mut raw = (json.len() as u32).to_ne_bytes().to_vec();
        raw.extend(json.as_bytes());
        let Incoming::Audio { data } = read_browser(&mut &raw[..]).unwrap() else {
            panic!()
        };
        assert_eq!(decode(&data), [0.0, 0.5, -1.0]);
        assert!(read_browser(&mut &[0xff; 8][..]).is_err());
    }

    #[test]
    fn responde_en_su_formato() {
        let mut out = vec![];
        write_browser(&mut out, &ToBrowser::Accepted).unwrap();
        assert_eq!(&out[4..], br#"{"op":"accepted"}"#);
    }
}
