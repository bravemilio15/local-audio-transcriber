//! Un archivo Ogg Opus normal, que cualquier reproductor abre. Sigue el RFC 7845.

use std::io::Write;

use application::Result;
use domain::{SAMPLE_RATE, ms_to_samples};
use opusic_c::{Application, Bitrate, Channels, Encoder, SampleRate};

use crate::{FRAME, io, opus};

/// Opus siempre cuenta el tiempo a 48 kHz.
const TICKS: u64 = 48_000 / SAMPLE_RATE as u64;
/// Un segundo de audio por página.
const PAGE_PACKETS: usize = 50;
const SERIAL: u32 = 1;

/// `read(desde, largo)` entrega el audio en milisegundos, a 16 kHz.
pub fn write_ogg(out: &mut impl Write, total_ms: u64, mut read: impl FnMut(u64, u64) -> Result<Vec<f32>>) -> Result<()> {
    let mut encoder = Encoder::new(Channels::Mono, SampleRate::Hz16000, Application::Audio).map_err(opus)?;
    encoder.set_bitrate(Bitrate::Value(32_000)).map_err(opus)?;
    let skip = encoder.get_look_ahead().map_err(opus)? as u64 * TICKS;

    let mut head = b"OpusHead\x01\x01".to_vec();
    head.extend((skip as u16).to_le_bytes());
    head.extend((SAMPLE_RATE as u32).to_le_bytes());
    head.extend([0, 0, 0]);
    let mut pages = Pages { out, number: 0 };
    pages.write(&[head], 0, true, false)?;
    let maker = b"Transcriptor local";
    let mut tags = b"OpusTags".to_vec();
    tags.extend((maker.len() as u32).to_le_bytes());
    tags.extend(maker);
    tags.extend(0u32.to_le_bytes());
    pages.write(&[tags], 0, false, false)?;

    // Se agrega silencio al final para que salga lo que el codificador retiene.
    let samples = ms_to_samples(total_ms) as u64;
    let end = skip + samples * TICKS;
    let frames = end.div_ceil(FRAME as u64 * TICKS).max(1);
    let (mut pending, mut asked) = (Vec::new(), 0);
    let (mut packets, mut buffer) = (vec![], [0u8; 1500]);
    for i in 0..frames {
        if pending.len() < FRAME {
            let len = total_ms.saturating_sub(asked).min(10_000);
            if len > 0 {
                let want = ms_to_samples(len);
                let mut pcm = read(asked, len)?;
                pcm.resize(want, 0.0);
                pending.extend(pcm);
                asked += len;
            }
            if pending.len() < FRAME {
                pending.resize(FRAME, 0.0);
            }
        }
        let n = encoder.encode_float_to_slice(&pending[..FRAME], &mut buffer).map_err(opus)?;
        pending.drain(..FRAME);
        packets.push(buffer[..n].to_vec());
        let last = i + 1 == frames;
        if packets.len() == PAGE_PACKETS || last {
            // La última página dice dónde termina de verdad.
            pages.write(&packets, ((i + 1) * FRAME as u64 * TICKS).min(end), false, last)?;
            packets.clear();
        }
    }
    Ok(())
}

struct Pages<'a, W> {
    out: &'a mut W,
    number: u32,
}

impl<W: Write> Pages<'_, W> {
    fn write(&mut self, packets: &[Vec<u8>], position: u64, first: bool, last: bool) -> Result<()> {
        let mut sizes = vec![];
        for p in packets {
            sizes.extend(std::iter::repeat_n(255u8, p.len() / 255));
            sizes.push((p.len() % 255) as u8);
        }
        let mut page = b"OggS\0".to_vec();
        page.push(if first { 2 } else { 0 } | if last { 4 } else { 0 });
        page.extend(position.to_le_bytes());
        page.extend(SERIAL.to_le_bytes());
        page.extend(self.number.to_le_bytes());
        page.extend([0; 4]);
        // Un segundo a 32 kbps son unos 4 KB: caben de sobra en los 255 trozos de una página.
        page.push(u8::try_from(sizes.len()).expect("la página cabe"));
        page.extend(sizes);
        packets.iter().for_each(|p| page.extend(p));
        let sum = checksum(&page);
        page[22..26].copy_from_slice(&sum.to_le_bytes());
        self.number += 1;
        self.out.write_all(&page).map_err(io)
    }
}

fn checksum(data: &[u8]) -> u32 {
    data.iter().fold(0u32, |sum, b| {
        (0..8).fold(sum ^ (*b as u32) << 24, |s, _| if s >> 31 == 1 { s << 1 ^ 0x04C1_1DB7 } else { s << 1 })
    })
}
