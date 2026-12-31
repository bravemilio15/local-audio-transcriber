//! Historial en SQLite, cifrado por completo con SQLCipher, incluido el índice de búsqueda.

use std::{
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use application::{Error, NewSession, Result, SessionInfo, TranscriptRepository};
use domain::{Segment, State, Track};
use rusqlite::{Connection, OptionalExtension, Row, params};

pub struct SqliteRepository {
    db: Mutex<Connection>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS sessions(
  id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, source TEXT NOT NULL, created INTEGER NOT NULL,
  duration_ms INTEGER NOT NULL DEFAULT 0, state TEXT NOT NULL, has_audio INTEGER NOT NULL DEFAULT 1,
  main_until INTEGER NOT NULL DEFAULT 0, mic_until INTEGER NOT NULL DEFAULT 0, trashed INTEGER);
CREATE TABLE IF NOT EXISTS segments(
  id INTEGER PRIMARY KEY AUTOINCREMENT, session INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  track TEXT NOT NULL, start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL, speaker INTEGER, sound TEXT,
  text TEXT NOT NULL, words TEXT NOT NULL DEFAULT '[]');
CREATE INDEX IF NOT EXISTS segments_by_time ON segments(session, start_ms);
CREATE TABLE IF NOT EXISTS speakers(
  session INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE, speaker INTEGER NOT NULL, name TEXT NOT NULL,
  PRIMARY KEY(session, speaker));
CREATE TABLE IF NOT EXISTS files(session INTEGER PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE, path TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS logos(source TEXT PRIMARY KEY, png BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(text, content='segments', content_rowid='id', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER IF NOT EXISTS segments_ai AFTER INSERT ON segments BEGIN
  INSERT INTO search(rowid, text) VALUES(new.id, new.text); END;
CREATE TRIGGER IF NOT EXISTS segments_ad AFTER DELETE ON segments BEGIN
  INSERT INTO search(search, rowid, text) VALUES('delete', old.id, old.text); END;
CREATE TRIGGER IF NOT EXISTS segments_au AFTER UPDATE OF text ON segments BEGIN
  INSERT INTO search(search, rowid, text) VALUES('delete', old.id, old.text);
  INSERT INTO search(rowid, text) VALUES(new.id, new.text); END;
PRAGMA user_version = 1;";

const INFO: &str = "s.id, s.title, s.source, s.created, s.duration_ms, s.state, s.has_audio,
  (SELECT count(DISTINCT speaker) FROM segments g WHERE g.session = s.id)
  + EXISTS(SELECT 1 FROM segments g WHERE g.session = s.id AND g.track = 'mic')";

fn fail(e: rusqlite::Error) -> Error {
    match e.sqlite_error_code() {
        Some(rusqlite::ErrorCode::DiskFull) => Error::DiskFull,
        Some(rusqlite::ErrorCode::NotADatabase) => Error::Storage("la clave no abre este historial".into()),
        _ => Error::Storage(e.to_string()),
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn state_name(s: State) -> &'static str {
    match s {
        State::Done => "done",
        State::Failed => "failed",
        _ => "recording",
    }
}

fn track_name(t: Track) -> &'static str {
    match t {
        Track::Main => "main",
        Track::Mic => "mic",
    }
}

fn info(r: &Row) -> rusqlite::Result<SessionInfo> {
    let state: String = r.get(5)?;
    Ok(SessionInfo {
        id: r.get(0)?,
        title: r.get(1)?,
        source: r.get(2)?,
        created: r.get(3)?,
        duration_ms: r.get::<_, i64>(4)? as u64,
        state: match state.as_str() {
            "done" => State::Done,
            "failed" => State::Failed,
            _ => State::Recording,
        },
        has_audio: r.get(6)?,
        people: r.get(7)?,
        snippet: None,
    })
}

fn insert(db: &Connection, session: i64, s: &Segment) -> rusqlite::Result<i64> {
    let words = serde_json::to_string(&s.words).unwrap_or_else(|_| "[]".into());
    db.prepare_cached("INSERT INTO segments(session, track, start_ms, end_ms, speaker, sound, text, words) VALUES(?,?,?,?,?,?,?,?)")?
        .execute(params![
            session,
            track_name(s.track),
            s.start_ms as i64,
            s.end_ms as i64,
            s.speaker,
            s.sound,
            s.text,
            words
        ])?;
    Ok(db.last_insert_rowid())
}

impl SqliteRepository {
    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Self> {
        let db = Connection::open(path).map_err(fail)?;
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        db.pragma_update(None, "key", format!("x'{hex}'")).map_err(fail)?;
        // Con una clave equivocada, esta primera lectura falla.
        db.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(())).map_err(fail)?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;")
            .map_err(fail)?;
        db.execute_batch(SCHEMA).map_err(fail)?;
        Ok(Self { db: Mutex::new(db) })
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        f(&self.db.lock().unwrap_or_else(|e| e.into_inner())).map_err(fail)
    }

    fn transaction<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        let mut db = self.db.lock().unwrap_or_else(|e| e.into_inner());
        let t = db.transaction().map_err(fail)?;
        let r = f(&t).map_err(fail)?;
        t.commit().map_err(fail)?;
        Ok(r)
    }
}

/// Convierte lo escrito en una búsqueda por comienzo de palabra, sin operadores.
fn query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

impl TranscriptRepository for SqliteRepository {
    fn create(&self, new: &NewSession) -> Result<i64> {
        self.transaction(|db| {
            db.execute(
                "INSERT INTO sessions(title, source, created, state) VALUES(?,?,?,'recording')",
                params![new.title, new.source, now()],
            )?;
            let id = db.last_insert_rowid();
            if let Some(path) = &new.file {
                db.execute("INSERT INTO files VALUES(?,?)", params![id, path])?;
            }
            Ok(id)
        })
    }

    fn append(&self, session: i64, track: Track, segments: &[Segment], saved_until_ms: u64) -> Result<Vec<Segment>> {
        self.transaction(|db| {
            let mut out = segments.to_vec();
            for s in &mut out {
                s.id = insert(db, session, s)?;
            }
            let sql = match track {
                Track::Main => "UPDATE sessions SET main_until = ?2, duration_ms = max(duration_ms, ?2) WHERE id = ?1",
                Track::Mic => "UPDATE sessions SET mic_until = ?2, duration_ms = max(duration_ms, ?2) WHERE id = ?1",
            };
            db.execute(sql, params![session, saved_until_ms as i64])?;
            Ok(out)
        })
    }

    fn saved_until(&self, session: i64, track: Track) -> Result<u64> {
        let column = if track == Track::Main { "main_until" } else { "mic_until" };
        self.with(|db| db.query_row(&format!("SELECT {column} FROM sessions WHERE id = ?"), [session], |r| r.get::<_, i64>(0)))
            .map(|v| v as u64)
    }

    fn replace(&self, session: i64, segments: &[Segment]) -> Result<()> {
        self.transaction(|db| {
            db.execute("DELETE FROM segments WHERE session = ?", [session])?;
            segments.iter().try_for_each(|s| insert(db, session, s).map(|_| ()))
        })
    }

    fn finish(&self, session: i64, state: State, duration_ms: u64, has_audio: bool) -> Result<()> {
        self.with(|db| {
            db.execute(
                "UPDATE sessions SET state = ?2, duration_ms = ?3, has_audio = ?4 WHERE id = ?1",
                params![session, state_name(state), duration_ms as i64, has_audio],
            )
            .map(|_| ())
        })
    }

    fn segments(&self, session: i64) -> Result<Vec<Segment>> {
        self.with(|db| {
            db.prepare_cached("SELECT id, track, start_ms, end_ms, speaker, sound, text, words FROM segments WHERE session = ? ORDER BY start_ms, id")?
                .query_map([session], |r| {
                    let (track, words): (String, String) = (r.get(1)?, r.get(7)?);
                    Ok(Segment {
                        id: r.get(0)?,
                        track: if track == "mic" { Track::Mic } else { Track::Main },
                        start_ms: r.get::<_, i64>(2)? as u64,
                        end_ms: r.get::<_, i64>(3)? as u64,
                        speaker: r.get(4)?,
                        sound: r.get(5)?,
                        text: r.get(6)?,
                        words: serde_json::from_str(&words).unwrap_or_default(),
                    })
                })?
                .collect()
        })
    }

    fn session(&self, id: i64) -> Result<SessionInfo> {
        self.with(|db| db.query_row(&format!("SELECT {INFO} FROM sessions s WHERE s.id = ?"), [id], info))
    }

    fn list(&self, search: &str) -> Result<Vec<SessionInfo>> {
        self.with(|db| {
            let Some(q) = query(search) else {
                return db
                    .prepare_cached(&format!(
                        "SELECT {INFO} FROM sessions s WHERE trashed IS NULL AND state != 'recording' ORDER BY created DESC, id DESC"
                    ))?
                    .query_map([], info)?
                    .collect();
            };
            let mut found: Vec<SessionInfo> = db
                .prepare_cached(&format!(
                    "SELECT {INFO}, (SELECT snippet(search, 0, '', '', '...', 14) FROM search JOIN segments g ON g.id = search.rowid
                       WHERE search MATCH ?1 AND g.session = s.id ORDER BY g.start_ms LIMIT 1) AS hit
                     FROM sessions s WHERE trashed IS NULL AND state != 'recording' AND hit IS NOT NULL ORDER BY created DESC, id DESC"
                ))?
                .query_map([&q], |r| {
                    Ok(SessionInfo {
                        snippet: r.get(8)?,
                        ..info(r)?
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            // También por título, que no está en el índice.
            let like = search.trim().to_lowercase();
            let titles: Vec<SessionInfo> = db
                .prepare_cached(&format!("SELECT {INFO} FROM sessions s WHERE trashed IS NULL AND state != 'recording'"))?
                .query_map([], info)?
                .collect::<rusqlite::Result<_>>()?;
            for t in titles {
                if t.title.to_lowercase().contains(&like) && !found.iter().any(|f| f.id == t.id) {
                    found.push(t);
                }
            }
            found.sort_by_key(|s| std::cmp::Reverse((s.created, s.id)));
            Ok(found)
        })
    }

    fn rename(&self, session: i64, title: &str) -> Result<()> {
        self.with(|db| db.execute("UPDATE sessions SET title = ?2 WHERE id = ?1", params![session, title]).map(|_| ()))
    }

    fn speaker_names(&self, session: i64) -> Result<Vec<(u8, String)>> {
        self.with(|db| {
            db.prepare_cached("SELECT speaker, name FROM speakers WHERE session = ? ORDER BY speaker")?
                .query_map([session], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }

    fn name_speaker(&self, session: i64, speaker: u8, name: &str) -> Result<()> {
        self.with(|db| {
            if name.trim().is_empty() {
                db.execute("DELETE FROM speakers WHERE session = ? AND speaker = ?", params![session, speaker])
            } else {
                db.execute(
                    "INSERT INTO speakers VALUES(?,?,?) ON CONFLICT DO UPDATE SET name = excluded.name",
                    params![session, speaker, name.trim()],
                )
            }
            .map(|_| ())
        })
    }

    fn merge_speakers(&self, session: i64, from: u8, into: u8) -> Result<()> {
        self.transaction(|db| {
            db.execute(
                "UPDATE segments SET speaker = ?3 WHERE session = ?1 AND speaker = ?2",
                params![session, from, into],
            )?;
            db.execute("DELETE FROM speakers WHERE session = ? AND speaker = ?", params![session, from])
                .map(|_| ())
        })
    }

    fn edit(&self, segment: i64, text: &str) -> Result<()> {
        self.with(|db| db.execute("UPDATE segments SET text = ?2 WHERE id = ?1", params![segment, text]).map(|_| ()))
    }

    fn trash(&self, session: i64) -> Result<()> {
        self.with(|db| {
            db.execute("UPDATE sessions SET trashed = ?2 WHERE id = ?1", params![session, now()])
                .map(|_| ())
        })
    }

    fn restore(&self, session: i64) -> Result<()> {
        self.with(|db| db.execute("UPDATE sessions SET trashed = NULL WHERE id = ?", [session]).map(|_| ()))
    }

    fn purge(&self, before: i64) -> Result<Vec<i64>> {
        self.transaction(|db| {
            let ids: Vec<i64> = db
                .prepare("SELECT id FROM sessions WHERE trashed < ?")?
                .query_map([before], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for id in &ids {
                // Se borra a mano para que el índice de búsqueda también lo olvide.
                db.execute("DELETE FROM segments WHERE session = ?", [id])?;
                db.execute("DELETE FROM sessions WHERE id = ?", [id])?;
            }
            db.execute("DELETE FROM logos WHERE source NOT IN (SELECT source FROM sessions)", [])?;
            Ok(ids)
        })
    }

    fn unfinished(&self) -> Result<Vec<SessionInfo>> {
        self.with(|db| {
            db.prepare(&format!(
                "SELECT {INFO} FROM sessions s WHERE trashed IS NULL AND state = 'recording' ORDER BY id"
            ))?
            .query_map([], info)?
            .collect()
        })
    }

    fn set_file(&self, session: i64, path: &str) -> Result<()> {
        self.with(|db| {
            db.execute(
                "INSERT INTO files VALUES(?,?) ON CONFLICT DO UPDATE SET path = excluded.path",
                params![session, path],
            )
            .map(|_| ())
        })
    }

    fn file(&self, session: i64) -> Result<Option<String>> {
        self.with(|db| db.query_row("SELECT path FROM files WHERE session = ?", [session], |r| r.get(0)).optional())
    }

    fn forget_audio(&self, session: i64) -> Result<()> {
        self.with(|db| db.execute("UPDATE sessions SET has_audio = 0 WHERE id = ?", [session]).map(|_| ()))
    }

    fn set_logo(&self, source: &str, png: &[u8]) -> Result<()> {
        self.with(|db| {
            db.execute(
                "INSERT INTO logos(source, png) VALUES(?1, ?2) ON CONFLICT(source) DO UPDATE SET png = ?2",
                params![source, png],
            )
            .map(|_| ())
        })
    }

    fn logos(&self) -> Result<Vec<(String, Vec<u8>)>> {
        self.with(|db| {
            db.prepare_cached("SELECT source, png FROM logos")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }

    fn setting(&self, key: &str) -> Result<Option<String>> {
        self.with(|db| db.query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional())
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.with(|db| {
            db.execute(
                "INSERT INTO settings VALUES(?,?) ON CONFLICT DO UPDATE SET value = excluded.value",
                [key, value],
            )
            .map(|_| ())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Word;

    fn seg(track: Track, start_ms: u64, speaker: Option<u8>, text: &str) -> Segment {
        Segment {
            id: 0,
            track,
            start_ms,
            end_ms: start_ms + 900,
            speaker,
            sound: None,
            text: text.into(),
            words: vec![Word {
                start_ms,
                end_ms: start_ms + 900,
                text: text.into(),
            }],
        }
    }
    fn repo() -> (tempfile::TempDir, SqliteRepository) {
        let dir = tempfile::tempdir().unwrap();
        let r = SqliteRepository::open(&dir.path().join("h.db"), &[9; 32]).unwrap();
        (dir, r)
    }
    fn saved(r: &SqliteRepository, title: &str, text: &str) -> i64 {
        let id = r
            .create(&NewSession {
                title: title.into(),
                source: "Discord".into(),
                ..NewSession::default()
            })
            .unwrap();
        r.append(id, Track::Main, &[seg(Track::Main, 0, Some(1), text)], 5000).unwrap();
        r.finish(id, State::Done, 5000, false).unwrap();
        id
    }

    #[test]
    fn guarda_y_busca_sin_importar_tildes() {
        let (_d, r) = repo();
        let id = saved(&r, "Reunión", "Mañana revisamos la configuración del servidor.");
        saved(&r, "Clase", "Otra cosa.");
        let hits = r.list("configuracion serv").unwrap();
        assert_eq!(hits.iter().map(|h| h.id).collect::<Vec<_>>(), [id]);
        assert!(hits[0].snippet.as_ref().unwrap().contains("configuración"));
        assert_eq!(r.list("clase").unwrap().len(), 1, "también busca en el título");
        assert_eq!(r.list("\"* OR").unwrap().len(), 0, "los símbolos no rompen la búsqueda");
        assert_eq!(r.list("  ").unwrap().len(), 2);
    }

    #[test]
    fn lo_guardado_vuelve_igual_y_lleva_la_cuenta_por_pista() {
        let (_d, r) = repo();
        let id = r.create(&NewSession::default()).unwrap();
        let s = r.append(id, Track::Main, &[seg(Track::Main, 1000, None, "Hola")], 4000).unwrap();
        r.append(id, Track::Mic, &[seg(Track::Mic, 500, None, "Buenas")], 2500).unwrap();
        let all = r.segments(id).unwrap();
        assert_eq!(all.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Buenas", "Hola"]);
        assert_eq!(all[1], s[0]);
        assert_eq!((r.saved_until(id, Track::Main).unwrap(), r.saved_until(id, Track::Mic).unwrap()), (4000, 2500));
        assert_eq!(r.unfinished().unwrap().len(), 1);
        assert!(r.list("").unwrap().is_empty(), "lo que está a medias no sale en el historial");
    }

    #[test]
    fn personas_edicion_y_borrado() {
        let (_d, r) = repo();
        let id = saved(&r, "A", "uno");
        r.replace(
            id,
            &[
                seg(Track::Main, 0, Some(1), "hola"),
                seg(Track::Main, 1000, Some(2), "adiós"),
                seg(Track::Mic, 2000, None, "yo"),
            ],
        )
        .unwrap();
        assert_eq!(r.session(id).unwrap().people, 3);
        r.name_speaker(id, 2, " Ana ").unwrap();
        r.name_speaker(id, 1, "Luis").unwrap();
        r.merge_speakers(id, 2, 1).unwrap();
        assert_eq!(r.speaker_names(id).unwrap(), [(1, "Luis".to_string())]);
        assert_eq!(r.session(id).unwrap().people, 2);
        let first = r.segments(id).unwrap()[0].id;
        r.edit(first, "corregido").unwrap();
        assert_eq!((r.list("corregido").unwrap().len(), r.list("hola").unwrap().len()), (1, 0));

        r.trash(id).unwrap();
        assert!(r.list("").unwrap().is_empty());
        r.restore(id).unwrap();
        assert_eq!(r.list("").unwrap().len(), 1);
        r.trash(id).unwrap();
        assert_eq!(r.purge(i64::MAX).unwrap(), [id]);
        r.restore(id).unwrap();
        assert!(r.list("corregido").unwrap().is_empty() && r.segments(id).unwrap().is_empty());
    }

    #[test]
    fn recuerda_el_archivo_original_hasta_borrar_la_sesion() {
        let (_d, r) = repo();
        let id = r
            .create(&NewSession {
                file: Some("C:/Videos/clase.mp4".into()),
                ..NewSession::default()
            })
            .unwrap();
        assert_eq!(r.file(id).unwrap().as_deref(), Some("C:/Videos/clase.mp4"));
        r.set_file(id, "D:/clase.mp4").unwrap();
        assert_eq!(r.file(id).unwrap().as_deref(), Some("D:/clase.mp4"));
        r.trash(id).unwrap();
        r.purge(i64::MAX).unwrap();
        assert_eq!(r.file(id).unwrap(), None);
    }

    #[test]
    fn olvida_los_logos_de_lo_borrado() {
        let (_d, r) = repo();
        let new = |source: &str| NewSession {
            source: source.into(),
            ..NewSession::default()
        };
        let (a, _) = (r.create(&new("Discord")).unwrap(), r.create(&new("Steam")).unwrap());
        for source in ["Discord", "Steam", "Discord"] {
            r.set_logo(source, b"png").unwrap();
        }
        assert_eq!(r.logos().unwrap().len(), 2);
        r.trash(a).unwrap();
        r.purge(i64::MAX).unwrap();
        assert_eq!(r.logos().unwrap(), [("Steam".to_string(), b"png".to_vec())]);
    }

    #[test]
    fn el_archivo_no_muestra_el_texto_y_exige_la_clave() {
        let (d, r) = repo();
        saved(&r, "Secreto", "palabraprivada");
        r.set_setting("tema", "oscuro").unwrap();
        drop(r);
        let path = d.path().join("h.db");
        for file in std::fs::read_dir(d.path()).unwrap().flatten() {
            let raw = std::fs::read(file.path()).unwrap();
            for word in [&b"palabraprivada"[..], b"Secreto", b"SQLite format"] {
                assert!(!raw.windows(word.len()).any(|w| w == word));
            }
        }
        assert!(matches!(SqliteRepository::open(&path, &[8; 32]), Err(Error::Storage(_))));
        let r = SqliteRepository::open(&path, &[9; 32]).unwrap();
        assert_eq!(r.setting("tema").unwrap().as_deref(), Some("oscuro"));
        assert_eq!(r.setting("nada").unwrap(), None);
    }
}
