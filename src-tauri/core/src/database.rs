//! Local SQLite storage: settings, inspections and benchmark history.

use crate::model::{BenchmarkRun, InspectionDocument, InspectionSummary};
use crate::settings::Settings;
use crate::{CoreError, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

/// Each entry moves the schema up by one version. Released entries must never be edited.
const MIGRATIONS: &[&str] = &["
    CREATE TABLE kv (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
    CREATE TABLE inspections (
        id TEXT PRIMARY KEY, created_at TEXT NOT NULL, label TEXT NOT NULL,
        device TEXT NOT NULL, imported INTEGER NOT NULL, document TEXT NOT NULL
    );
    CREATE INDEX inspections_created ON inspections (created_at DESC);
    CREATE TABLE benchmarks (id TEXT PRIMARY KEY, at TEXT NOT NULL, run TEXT NOT NULL);
    CREATE INDEX benchmarks_at ON benchmarks (at DESC);
"];
const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;
const APPLICATION_ID: i32 = 0x5043_4931; // "PCI1"
const SETTINGS_KEY: &str = "settings";

pub struct Database {
    conn: Connection,
    path: PathBuf,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        migrate(&mut conn)?;
        Ok(Self { conn, path: path.to_owned() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let text: Option<String> =
            self.conn.query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        text.map(|t| serde_json::from_str(&t)).transpose().map_err(Into::into)
    }

    pub fn put<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.conn.execute(
            "INSERT INTO kv VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn settings(&self) -> Result<Settings> {
        Ok(self.get::<Settings>(SETTINGS_KEY)?.unwrap_or_default().normalized())
    }

    pub fn save_settings(&self, settings: Settings) -> Result<Settings> {
        let settings = settings.normalized();
        self.put(SETTINGS_KEY, &settings)?;
        Ok(settings)
    }

    pub fn save_inspection(&self, doc: &InspectionDocument, imported: bool) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO inspections VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![doc.id, doc.created_at, doc.label, device_name(doc), imported, serde_json::to_string(doc)?],
        )?;
        Ok(())
    }

    pub fn inspections(&self) -> Result<Vec<InspectionSummary>> {
        let mut st = self.conn.prepare(
            "SELECT id, created_at, label, imported, device, length(CAST(document AS BLOB))
             FROM inspections ORDER BY created_at DESC",
        )?;
        let rows = st.query_map([], |r| {
            Ok(InspectionSummary {
                id: r.get(0)?,
                created_at: r.get(1)?,
                label: r.get(2)?,
                imported: r.get(3)?,
                device: r.get(4)?,
                size_bytes: r.get::<_, i64>(5)?.unsigned_abs(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn inspection(&self, id: &str) -> Result<InspectionDocument> {
        let text: Option<String> =
            self.conn.query_row("SELECT document FROM inspections WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        let text = text.ok_or_else(|| CoreError::NotFound("This inspection no longer exists.".into()))?;
        Ok(serde_json::from_str(&text)?)
    }

    pub fn delete_inspection(&self, id: &str) -> Result<()> {
        match self.conn.execute("DELETE FROM inspections WHERE id = ?1", [id])? {
            0 => Err(CoreError::NotFound("This inspection no longer exists.".into())),
            _ => Ok(()),
        }
    }

    pub fn save_benchmark(&self, run: &BenchmarkRun) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO benchmarks VALUES (?1, ?2, ?3)",
            params![run.id, run.at, serde_json::to_string(run)?],
        )?;
        Ok(())
    }

    pub fn benchmarks(&self) -> Result<Vec<BenchmarkRun>> {
        let mut st = self.conn.prepare("SELECT run FROM benchmarks ORDER BY at DESC, rowid DESC LIMIT 500")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }

    pub fn clear_benchmarks(&self) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM benchmarks", [])?)
    }

    /// Writes a consistent copy of the whole database, also while it is in use.
    pub fn backup_to(&self, target: &Path) -> Result<()> {
        if target == self.path {
            return Err(CoreError::InvalidInput("Choose a file other than the active database.".into()));
        }
        let mut out = Connection::open(target)?;
        copy(&self.conn, &mut out)
    }

    /// Replaces all data with a backup, after checking that it is one of ours and intact.
    pub fn restore_from(&mut self, source: &Path) -> Result<()> {
        let invalid = |_| CoreError::Import("This file is not a PC Inspect backup.".into());
        let src = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let app: i32 = src.pragma_query_value(None, "application_id", |r| r.get(0)).map_err(invalid)?;
        let version: u32 = src.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(invalid)?;
        if app != APPLICATION_ID || version == 0 {
            return Err(CoreError::Import("This file is not a PC Inspect backup.".into()));
        }
        if version > SCHEMA_VERSION {
            return Err(CoreError::Import("This backup was made by a newer version of PC Inspect.".into()));
        }
        let check: String = src.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(invalid)?;
        if check != "ok" {
            return Err(CoreError::Import("This backup is damaged and was not restored.".into()));
        }
        copy(&src, &mut self.conn)?;
        migrate(&mut self.conn)
    }
}

fn copy(from: &Connection, to: &mut Connection) -> Result<()> {
    let job = rusqlite::backup::Backup::new(from, to)?;
    job.run_to_completion(256, std::time::Duration::ZERO, None)?;
    Ok(())
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(CoreError::Unsupported("The local database was created by a newer version of PC Inspect.".into()));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn device_name(doc: &InspectionDocument) -> String {
    let Some(s) = doc.inventory.system.get() else { return "Unknown device".into() };
    let parts: Vec<&str> = [&s.manufacturer, &s.model].iter().filter_map(|r| r.get()).map(String::as_str).collect();
    if parts.is_empty() { "Unknown device".into() } else { parts.join(" ") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn doc(id: &str) -> InspectionDocument {
        InspectionDocument {
            format: "pc-inspect/inspection".into(),
            schema_version: 1,
            app_version: "0".into(),
            id: id.into(),
            created_at: "2026-01-01T00:00:00+06:00".into(),
            label: "ল্যাপটপ ১".into(),
            redacted: vec![],
            inventory: Inventory::default(),
            diagnostics: vec![],
            benchmarks: vec![],
            physical: vec![],
            notes: String::new(),
            deal: None,
            assessment: None,
        }
    }

    #[test]
    fn inspections_round_trip_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("a.db")).unwrap();
        db.save_inspection(&doc("x"), false).unwrap();
        assert_eq!(db.inspection("x").unwrap(), doc("x"));
        assert_eq!(db.inspections().unwrap()[0].device, "Unknown device");
        db.delete_inspection("x").unwrap();
        assert_eq!(db.inspection("x").unwrap_err().code(), "not_found");
    }

    #[test]
    fn settings_default_and_are_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("a.db")).unwrap();
        assert_eq!(db.settings().unwrap(), Settings::default());
        let saved = db.save_settings(Settings { refresh_ms: 1, ..Default::default() }).unwrap();
        assert_eq!(saved.refresh_ms, 500);
        // A settings file written by an older version may lack fields.
        db.put("settings", &serde_json::json!({ "theme": "dark" })).unwrap();
        assert_eq!(db.settings().unwrap().refresh_ms, 2000);
    }

    #[test]
    fn backup_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(&dir.path().join("a.db")).unwrap();
        db.save_inspection(&doc("x"), true).unwrap();
        let backup = dir.path().join("b.db");
        db.backup_to(&backup).unwrap();
        db.delete_inspection("x").unwrap();
        db.restore_from(&backup).unwrap();
        assert!(db.inspections().unwrap()[0].imported);
    }

    #[test]
    fn restore_rejects_foreign_files_and_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(&dir.path().join("a.db")).unwrap();
        db.save_inspection(&doc("x"), false).unwrap();
        let text = dir.path().join("t.db");
        std::fs::write(&text, "not a database at all, just text that is long enough to look like one").unwrap();
        assert_eq!(db.restore_from(&text).unwrap_err().code(), "import");
        let other = dir.path().join("o.db");
        Connection::open(&other).unwrap().execute_batch("CREATE TABLE t (a)").unwrap();
        assert_eq!(db.restore_from(&other).unwrap_err().code(), "import");
        assert_eq!(db.inspections().unwrap().len(), 1);
    }
}
