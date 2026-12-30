use crate::model::{Item, Session};
use anyhow::Result;
use rusqlite::{Connection, params};
use std::path::PathBuf;
pub fn dir() -> PathBuf {
    #[cfg(test)]
    {
        static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
        DIR.get_or_init(|| tempfile::tempdir().unwrap())
            .path()
            .to_owned()
    }
    #[cfg(not(test))]
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("FilePilot")
}
pub fn open() -> Result<Connection> {
    std::fs::create_dir_all(dir())?;
    let c = Connection::open(dir().join("library.sqlite3"))?;
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
 CREATE TABLE IF NOT EXISTS state(id INTEGER PRIMARY KEY,data TEXT);
 CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY,stamp TEXT,data TEXT);",
    )?;
    Ok(c)
}
pub fn load(c: &Connection) -> Result<Session> {
    use rusqlite::OptionalExtension;
    let data: Option<String> = c
        .query_row("SELECT data FROM state WHERE id=1", [], |r| r.get(0))
        .optional()?;
    Ok(data
        .map(|d| serde_json::from_str(&d))
        .transpose()?
        .unwrap_or_default())
}
pub fn save(c: &Connection, s: &Session) -> Result<()> {
    c.execute(
        "REPLACE INTO state VALUES(1,?)",
        [serde_json::to_string(s)?],
    )?;
    Ok(())
}
pub fn cached(c: &Connection, f: &Item) -> Option<Item> {
    let data: String = c
        .prepare_cached("SELECT data FROM files WHERE path=? AND stamp=?")
        .ok()?
        .query_row(
            params![f.path.to_str()?, serde_json::to_string(&f.stamp).ok()?],
            |r| r.get(0),
        )
        .ok()?;
    serde_json::from_str(&data).ok()
}
pub fn index<'a>(c: &mut Connection, items: impl Iterator<Item = &'a Item>) -> Result<()> {
    let tx = c.transaction()?;
    {
        let mut q = tx.prepare("REPLACE INTO files VALUES(?,?,?)")?;
        for f in items {
            q.execute(params![
                f.path.to_string_lossy(),
                serde_json::to_string(&f.stamp)?,
                serde_json::to_string(f)?
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}
