//! Guarda la clave del historial en el almacén de credenciales del sistema.

use application::{Error, KeyStore, Result};
use keyring::Entry;
use sha2::{Digest, Sha256};

/// Sin I, L, O ni U: se confunden al copiar a mano.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub struct SystemKeyStore {
    service: String,
}

impl SystemKeyStore {
    pub fn new(service: &str) -> Self {
        Self { service: service.into() }
    }

    fn entry(&self) -> Result<Entry> {
        Entry::new(&self.service, "historial").map_err(fail)
    }

    fn save(&self, key: &[u8; 32]) -> Result<()> {
        self.entry()?.set_secret(key).map_err(fail)
    }
}

fn fail(e: keyring::Error) -> Error {
    Error::Storage(format!("el almacén de credenciales respondió: {e}"))
}

impl KeyStore for SystemKeyStore {
    fn load(&self) -> Result<Option<[u8; 32]>> {
        match self.entry()?.get_secret() {
            Ok(secret) => secret.try_into().map(Some).map_err(|_| Error::Storage("la clave guardada está dañada".into())),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(fail(e)),
        }
    }

    fn create(&self) -> Result<[u8; 32]> {
        let mut key = [0; 32];
        getrandom::fill(&mut key).map_err(|e| Error::Other(e.to_string()))?;
        self.save(&key)?;
        Ok(key)
    }

    fn recovery_code(&self) -> Result<String> {
        Ok(encode(&self.load()?.ok_or_else(|| Error::Storage("todavía no hay una clave".into()))?))
    }

    fn restore(&self, code: &str) -> Result<[u8; 32]> {
        let key = decode(code).ok_or_else(|| Error::Other("El código no es correcto. Revisa que esté completo.".into()))?;
        self.save(&key)?;
        Ok(key)
    }
}

/// Clave más un control de tres bytes, para detectar un error al escribirla.
fn encode(key: &[u8; 32]) -> String {
    let mut data = key.to_vec();
    data.extend(&Sha256::digest(key)[..3]);
    let mut out = String::new();
    let (mut buffer, mut bits, mut n) = (0u32, 0, 0);
    for byte in data {
        buffer = buffer << 8 | byte as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            if n > 0 && n % 4 == 0 {
                out.push('-');
            }
            out.push(ALPHABET[(buffer >> bits & 31) as usize] as char);
            n += 1;
        }
    }
    out
}

fn decode(code: &str) -> Option<[u8; 32]> {
    let (mut buffer, mut bits, mut data) = (0u32, 0, Vec::new());
    for c in code.chars().filter(|c| c.is_alphanumeric()) {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let value = ALPHABET.iter().position(|a| *a as char == c)? as u32;
        buffer = buffer << 5 | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            data.push((buffer >> bits) as u8);
        }
    }
    let key: [u8; 32] = data.get(..32)?.try_into().ok()?;
    (data.len() == 35 && data[32..] == Sha256::digest(key)[..3]).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_codigo_recupera_la_clave() {
        let key: [u8; 32] = std::array::from_fn(|i| (i * 37 + 5) as u8);
        let code = encode(&key);
        assert_eq!(code.len(), 56 + 13);
        assert_eq!(decode(&code), Some(key));
        assert_eq!(decode(&code.to_lowercase().replace('-', " ").replace('0', "o")), Some(key));
    }

    #[test]
    fn detecta_errores_al_copiar() {
        let code = encode(&[7; 32]);
        let wrong = if code.starts_with('0') { "1" } else { "0" }.to_string() + &code[1..];
        assert_eq!(decode(&wrong), None);
        assert_eq!(decode(&code[..50]), None);
        assert_eq!(decode(""), None);
    }

    /// Usa el almacén real de Windows; el servidor de pruebas lo tiene.
    #[test]
    #[cfg(windows)]
    fn guarda_en_windows() {
        let store = SystemKeyStore::new("local-audio-transcriber-prueba");
        let key = store.create().unwrap();
        assert_eq!(store.load().unwrap(), Some(key));
        assert_eq!(store.restore(&store.recovery_code().unwrap()).unwrap(), key);
        store.entry().unwrap().delete_credential().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }
}
