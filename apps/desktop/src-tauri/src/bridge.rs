//! Recibe el audio de una pestaña desde la extensión del navegador.
//!
//! El navegador inicia `transcriber-bridge`, que se conecta a un canal local del
//! usuario. No se abre ningún puerto de red.

use std::{
    io::BufReader,
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    time::Duration,
};

use application::{AudioSource, Block, Result};
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*};
use protocol::{BRIDGE_CHANNEL, FromBrowser, ToBrowser};
use tauri::AppHandle;

use crate::sessions::{Job, start};

struct TabSource(Receiver<Vec<f32>>);

impl AudioSource for TabSource {
    fn next(&mut self) -> Result<Block> {
        match self.0.recv_timeout(Duration::from_millis(20)) {
            Ok(mut pcm) => {
                while let Ok(more) = self.0.try_recv() {
                    pcm.extend(more);
                }
                Ok(Block::Audio(pcm))
            }
            Err(RecvTimeoutError::Timeout) => Ok(Block::Idle),
            Err(RecvTimeoutError::Disconnected) => Ok(Block::End),
        }
    }
    fn live(&self) -> bool {
        true
    }
}

pub fn listen(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(name) = BRIDGE_CHANNEL.to_ns_name::<GenericNamespaced>() else { return };
        let listener = match ListenerOptions::new().name(name).create_sync() {
            Ok(l) => l,
            Err(e) => return eprintln!("no se pudo abrir el canal del navegador: {e}"),
        };
        for stream in listener.incoming().flatten() {
            let app = app.clone();
            std::thread::spawn(move || serve(&app, stream));
        }
    });
}

fn serve(app: &AppHandle, stream: Stream) {
    let mut receive = BufReader::new(&stream);
    let mut audio: Option<SyncSender<Vec<f32>>> = None;
    while let Ok((message, pcm)) = protocol::read::<FromBrowser>(&mut receive) {
        let reply = match message {
            FromBrowser::Start { title } => {
                let (tx, rx) = sync_channel(1000);
                let title = if title.trim().is_empty() {
                    "Pestaña del navegador".to_string()
                } else {
                    title.chars().take(200).collect()
                };
                match start(
                    app,
                    Job::New {
                        main: Box::new(TabSource(rx)),
                        mic: None,
                        title,
                        source: "la pestaña".into(),
                        file: None,
                    },
                ) {
                    Ok(()) => {
                        audio = Some(tx);
                        crate::show_window(app);
                        Some(ToBrowser::Accepted)
                    }
                    Err(e) => Some(ToBrowser::Rejected { reason: e.to_string() }),
                }
            }
            // Si la sesión terminó desde la app, se avisa al navegador para que suelte la pestaña.
            FromBrowser::Audio => match &audio {
                Some(tx) if tx.send(pcm).is_err() => {
                    audio = None;
                    Some(ToBrowser::Stop)
                }
                _ => None,
            },
            FromBrowser::Stop => {
                audio = None;
                None
            }
        };
        if let Some(reply) = reply
            && protocol::write(&mut &stream, &reply, &[]).is_err()
        {
            break;
        }
    }
}
