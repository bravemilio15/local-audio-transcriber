//! Entrega a la ventana el audio guardado y el archivo original, por partes.
//!
//! La ventana los pide como `sonido:/12` y `sonido:/12/original`. Solo nombra la transcripción:
//! la ruta sale del historial cifrado, así que desde la ventana no se puede leer otro archivo.

use std::{
    borrow::Cow,
    fs::File,
    io::{Read as _, Seek, SeekFrom},
    path::Path,
};

use application::{AudioStore, Error, Result, TranscriptRepository};
use domain::{SAMPLE_RATE, Track};
use tauri::{
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    http::{Request, Response, StatusCode, header},
};

use crate::state::{AppState, Library};

pub const SCHEME: &str = "sonido";
const HEADER: u64 = 44;
/// Dos bytes por muestra, 16 muestras por milisegundo.
const PER_MS: u64 = SAMPLE_RATE as u64 / 1000 * 2;
/// Lo más que se entrega de una vez: medio minuto de audio.
const PIECE: u64 = 1 << 20;

pub fn is_video(path: &Path) -> bool {
    extension(path).is_some_and(|e| ["mp4", "mov", "mkv", "webm"].contains(&e.as_str()))
}

pub fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_string_lossy().to_lowercase())
}

pub fn duration(l: &Library, id: i64) -> Result<u64> {
    Ok(l.audio.duration_ms(id, Track::Main)?.max(l.audio.duration_ms(id, Track::Mic)?))
}

/// Comienzo de un WAV mono de 16 bits.
pub fn header(len_ms: u64) -> Vec<u8> {
    let bytes = (len_ms * PER_MS).min(u32::MAX as u64 - 36) as u32;
    let mut wav = Vec::with_capacity(HEADER as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend((SAMPLE_RATE as u32).to_le_bytes());
    wav.extend((SAMPLE_RATE as u32 * 2).to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend(bytes.to_le_bytes());
    wav
}

/// La app y el micrófono juntos, con el largo exacto que se pide.
pub fn mixed(l: &Library, id: i64, from_ms: u64, len_ms: u64) -> Result<Vec<f32>> {
    let mut pcm = l.audio.read(id, Track::Main, from_ms, len_ms)?;
    let mic = l.audio.read(id, Track::Mic, from_ms, len_ms)?;
    pcm.resize((len_ms * PER_MS / 2) as usize, 0.0);
    pcm.iter_mut().zip(&mic).for_each(|(a, b)| *a = (*a + b).clamp(-1.0, 1.0));
    Ok(pcm)
}

/// Lo mismo, como lo lleva un WAV.
pub fn samples(l: &Library, id: i64, from_ms: u64, len_ms: u64) -> Result<Vec<u8>> {
    Ok(mixed(l, id, from_ms, len_ms)?
        .iter()
        .flat_map(|v| ((v * 32767.0) as i16).to_le_bytes())
        .collect())
}

/// `bytes=desde-hasta`, limitado a un trozo. `None` si pide algo que no existe.
fn piece(range: Option<&str>, total: u64) -> Option<(u64, u64)> {
    let (from, to) = match range.and_then(|r| r.strip_prefix("bytes=")).and_then(|r| r.split_once('-')) {
        None => (0, None),
        Some(("", last)) => (total.saturating_sub(last.parse().ok()?), None),
        Some((from, to)) => (from.parse().ok()?, to.parse::<u64>().ok().map(|t| t + 1)),
    };
    let to = to.unwrap_or(total).min(total).min(from + PIECE);
    (from < to).then_some((from, to))
}

/// Bytes `[from, to)` del audio guardado, como si fuera un solo WAV.
fn stored(from: u64, to: u64, len_ms: u64, read: impl FnOnce(u64, u64) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    let mut out = header(len_ms)[from.min(HEADER) as usize..to.min(HEADER) as usize].to_vec();
    if to > HEADER {
        let (a, b) = (from.max(HEADER) - HEADER, to - HEADER);
        let (first, last) = (a / PER_MS, b.div_ceil(PER_MS));
        let data = read(first, last - first)?;
        let skip = (a - first * PER_MS) as usize;
        out.extend(&data[skip..skip + (b - a) as usize]);
    }
    Ok(out)
}

fn kind(path: &Path) -> &'static str {
    match extension(path).as_deref() {
        Some("ogg" | "opus" | "oga") => "audio/ogg",
        Some("mp3") => "audio/mpeg",
        Some("m4a" | "aac") => "audio/mp4",
        Some("wav") => "audio/wav",
        Some("flac") => "audio/flac",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        _ => "video/mp4",
    }
}

/// Lee los bytes `[desde, hasta)`.
type Read = Box<dyn FnOnce(u64, u64) -> Result<Vec<u8>>>;
type Body = Cow<'static, [u8]>;

fn read(state: &AppState, path: &str, range: Option<&str>) -> Result<Response<Body>> {
    let missing = || Error::Other("no existe".into());
    let l = state.library()?;
    let (id, original) = match path.trim_matches('/').split_once('/') {
        Some((id, "original")) => (id, true),
        _ => (path.trim_matches('/'), false),
    };
    let id: i64 = id.parse().map_err(|_| missing())?;
    let (total, kind, body): (u64, _, Read) = if original {
        let path = l.repo.file(id)?.ok_or_else(missing)?;
        let mut file = File::open(&path).map_err(|_| missing())?;
        let total = file.metadata().map_err(|_| missing())?.len();
        let body = move |from, to| {
            let mut out = vec![0; (to - from) as usize];
            file.seek(SeekFrom::Start(from))
                .and_then(|_| file.read_exact(&mut out))
                .map_err(|e| Error::Audio(e.to_string()))?;
            Ok(out)
        };
        (total, kind(Path::new(&path)), Box::new(body))
    } else {
        let len = duration(&l, id)?;
        if len == 0 {
            return Err(missing());
        }
        let body = move |from, to| stored(from, to, len, |a, n| samples(&l, id, a, n));
        (HEADER + len * PER_MS, "audio/wav", Box::new(body))
    };
    let reply = Response::builder().header(header::CONTENT_TYPE, kind).header(header::ACCEPT_RANGES, "bytes");
    let reply = match piece(range, total) {
        Some((from, to)) => reply
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {from}-{}/{total}", to - 1))
            .header(header::CONTENT_LENGTH, to - from)
            .body(Cow::Owned(body(from, to)?)),
        None => reply
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{total}"))
            .body(Cow::Borrowed(&[][..])),
    };
    reply.map_err(|e| Error::Other(e.to_string()))
}

pub fn answer<R: Runtime>(context: UriSchemeContext<'_, R>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = context.app_handle().clone();
    let allowed = context.webview_label() == "main";
    // Descifrar tarda: no puede hacer esperar a la ventana.
    std::thread::spawn(move || {
        let range = request.headers().get(header::RANGE).and_then(|r| r.to_str().ok());
        let reply = if allowed {
            read(&app.state::<AppState>(), request.uri().path(), range)
        } else {
            Err(Error::Other("no permitido".into()))
        };
        responder.respond(reply.unwrap_or_else(|_| {
            let mut empty = Response::new(Cow::Borrowed(&[][..]));
            *empty.status_mut() = StatusCode::NOT_FOUND;
            empty
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entiende_los_tramos_que_pide_la_ventana() {
        assert_eq!(piece(None, 100), Some((0, 100)));
        assert_eq!(piece(Some("bytes=0-"), 5 * PIECE), Some((0, PIECE)));
        assert_eq!(piece(Some("bytes=10-19"), 100), Some((10, 20)));
        assert_eq!(piece(Some("bytes=90-500"), 100), Some((90, 100)));
        assert_eq!(piece(Some("bytes=-5"), 100), Some((95, 100)));
        assert_eq!(piece(Some("bytes=100-"), 100), None);
        assert_eq!(piece(Some("bytes=x-"), 100), None);
    }

    /// Pedido de a pedazos, el archivo es el mismo que entero.
    #[test]
    fn los_pedazos_forman_un_solo_audio() {
        let sound: Vec<u8> = (0..10 * PER_MS).map(|i| i as u8).collect();
        let get = |from, to| stored(from, to, 10, |a, n| Ok(sound[(a * PER_MS) as usize..((a + n) * PER_MS) as usize].to_vec())).unwrap();
        let total = HEADER + 10 * PER_MS;
        let whole = get(0, total);
        assert_eq!(whole.len() as u64, total);
        assert_eq!(whole[HEADER as usize..], sound);
        for size in [1, 7, 44, 45, 100] {
            let parts: Vec<u8> = (0..total).step_by(size).flat_map(|a| get(a, (a + size as u64).min(total))).collect();
            assert_eq!(parts, whole, "{size}");
        }
    }

    #[test]
    fn reconoce_los_videos() {
        assert!(is_video(Path::new("Clase.MP4")) && !is_video(Path::new("nota.ogg")) && !is_video(Path::new("sin")));
    }
}
