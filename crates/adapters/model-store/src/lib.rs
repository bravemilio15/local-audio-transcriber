//! Descarga los modelos desde Hugging Face, comprueba su huella y los guarda en disco.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::PathBuf,
    time::Duration,
};

use application::{Error, ModelId, ModelStore, Result};
use sha2::{Digest, Sha256};

struct Model {
    file: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

fn model(id: ModelId) -> Model {
    match id {
        ModelId::Large => Model {
            file: "cohere-transcribe-2.0-Q8_0.gguf",
            url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf/resolve/main/cohere-transcribe-2.0-Q8_0.gguf",
            size: 2_352_361_856,
            sha256: "5541edf296d1c2eac72aa299d653ad750dc1161c8986e1a3df560c3f1507d9ca",
        },
        ModelId::Light => Model {
            file: "cohere-transcribe-2.0-nano-Q8_0.gguf",
            url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/main/cohere-transcribe-2.0-nano-Q8_0.gguf",
            size: 527_797_280,
            sha256: "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
        },
        ModelId::Speakers => Model {
            file: "Nemotron-3-Diarization-Q8_0.gguf",
            url: "https://huggingface.co/handy-computer/Nemotron-3-Diarization-gguf/resolve/main/Nemotron-3-Diarization-Q8_0.gguf",
            size: 108_664_384,
            sha256: "8bb6dbb3de10c94f2b413e83e0219f6a7c4a86e3a9be3074e2b46e17b9770028",
        },
        ModelId::Sounds => Model {
            file: "zipformer-small-audio-tagging.int8.onnx",
            url: "https://huggingface.co/k2-fsa/sherpa-onnx-zipformer-small-audio-tagging-2024-04-15/resolve/main/model.int8.onnx",
            size: 27_038_066,
            sha256: "69304b8a1b96bbe6b7d16c24079f0732c65faf3568a14cb82a8238c709afe76c",
        },
        ModelId::SoundLabels => Model {
            file: "audioset-labels.csv",
            url: "https://huggingface.co/k2-fsa/sherpa-onnx-zipformer-small-audio-tagging-2024-04-15/resolve/main/class_labels_indices.csv",
            size: 14_675,
            sha256: "cdd1049833c4b86127c2773ac0d14a2754b6a6d0d1798002ed5c66e699708429",
        },
    }
}

pub struct DiskModelStore {
    dir: PathBuf,
}

impl DiskModelStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Copia modelos ya descargados desde otra carpeta, si están completos y son los correctos.
    pub fn import(&self, from: &std::path::Path, progress: &mut dyn FnMut(u64, u64)) -> Result<usize> {
        fs::create_dir_all(&self.dir).map_err(disk)?;
        let found: Vec<Model> = [ModelId::Large, ModelId::Light, ModelId::Speakers, ModelId::Sounds, ModelId::SoundLabels]
            .into_iter()
            .filter(|id| !self.ready(*id))
            .map(model)
            .filter(|m| fs::metadata(from.join(m.file)).is_ok_and(|f| f.len() == m.size))
            .collect();
        let total = found.iter().map(|m| m.size).sum();
        let (mut done, mut buffer) = (0, vec![0; 4 << 20]);
        for m in &found {
            let part = self.part(m);
            let (mut source, mut copy) = (File::open(from.join(m.file)).map_err(disk)?, File::create(&part).map_err(disk)?);
            loop {
                let n = source.read(&mut buffer).map_err(disk)?;
                if n == 0 {
                    break;
                }
                copy.write_all(&buffer[..n]).map_err(disk)?;
                done += n as u64;
                progress(done, total);
            }
            copy.sync_all().map_err(disk)?;
            drop(copy);
            self.accept(m, &part)?;
        }
        Ok(found.len())
    }

    fn part(&self, m: &Model) -> PathBuf {
        self.dir.join(format!("{}.part", m.file))
    }

    /// Comprueba la huella y solo entonces le da su nombre definitivo.
    fn accept(&self, m: &Model, part: &PathBuf) -> Result<()> {
        let mut file = File::open(part).map_err(disk)?;
        let (mut hash, mut buffer) = (Sha256::new(), vec![0; 1 << 20]);
        loop {
            let n = file.read(&mut buffer).map_err(disk)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != m.sha256 {
            let _ = fs::remove_file(part);
            return Err(Error::Other("La descarga llegó dañada. Vuelve a intentarlo.".into()));
        }
        fs::rename(part, self.dir.join(m.file)).map_err(disk)
    }
}

fn disk(e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::StorageFull {
        Error::DiskFull
    } else {
        Error::Storage(e.to_string())
    }
}

impl ModelStore for DiskModelStore {
    fn ready(&self, id: ModelId) -> bool {
        let m = model(id);
        fs::metadata(self.dir.join(m.file)).is_ok_and(|f| f.len() == m.size)
    }

    fn size(&self, id: ModelId) -> u64 {
        model(id).size
    }

    fn path(&self, id: ModelId) -> PathBuf {
        self.dir.join(model(id).file)
    }

    fn download(&self, id: ModelId, progress: &mut dyn FnMut(u64) -> bool) -> Result<()> {
        if self.ready(id) {
            return Ok(());
        }
        fs::create_dir_all(&self.dir).map_err(disk)?;
        let m = model(id);
        let part = self.part(&m);
        let mut done = fs::metadata(&part).map_or(0, |f| f.len());
        if done > m.size {
            let _ = fs::remove_file(&part);
            done = 0;
        }
        if done < m.size {
            let offline = |_| Error::Other("No se pudo descargar. Revisa tu conexión; seguirá donde quedó.".into());
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_connect(Some(Duration::from_secs(20)))
                .timeout_recv_response(Some(Duration::from_secs(30)))
                .build()
                .into();
            let mut response = agent.get(m.url).header("Range", format!("bytes={done}-")).call().map_err(offline)?;
            if response.status() != 206 {
                done = 0; // el servidor lo manda completo
            }
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .append(done > 0)
                .truncate(done == 0)
                .open(&part)
                .map_err(disk)?;
            let (mut body, mut buffer) = (response.body_mut().as_reader(), vec![0; 1 << 18]);
            while done < m.size {
                let n = body
                    .read(&mut buffer)
                    .map_err(|_| Error::Other("Se cortó la conexión. Al reintentar seguirá donde quedó.".into()))?;
                if n == 0 {
                    return Err(Error::Other("Se cortó la conexión. Al reintentar seguirá donde quedó.".into()));
                }
                file.write_all(&buffer[..n]).map_err(disk)?;
                done += n as u64;
                if !progress(done) {
                    return Err(Error::Other("Descarga en pausa.".into()));
                }
            }
            file.sync_all().map_err(disk)?;
        }
        self.accept(&m, &part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_un_archivo_del_tamano_correcto_pero_distinto() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let m = model(ModelId::SoundLabels);
        fs::write(b.path().join(m.file), vec![b'x'; m.size as usize]).unwrap();
        let store = DiskModelStore::new(a.path().into());
        assert!(store.import(b.path(), &mut |_, _| {}).is_err());
        assert!(!store.ready(ModelId::SoundLabels));
        assert_eq!(fs::read_dir(a.path()).unwrap().count(), 0, "no deja restos");
    }

    /// Necesita internet: se pide a mano o en el servidor de pruebas.
    #[test]
    #[ignore]
    fn descarga_y_continua() {
        let dir = tempfile::tempdir().unwrap();
        let store = DiskModelStore::new(dir.path().into());
        assert!(store.download(ModelId::Sounds, &mut |n| n < 5_000_000).is_err());
        let half = fs::metadata(store.part(&model(ModelId::Sounds))).unwrap().len();
        assert!(half >= 5_000_000);
        let mut first = 0;
        store
            .download(ModelId::Sounds, &mut |n| {
                if first == 0 {
                    first = n;
                }
                true
            })
            .unwrap();
        assert!(first > half, "continuó desde {half}, no desde cero");
        assert!(store.ready(ModelId::Sounds));
        store.download(ModelId::SoundLabels, &mut |_| true).unwrap();
    }
}
