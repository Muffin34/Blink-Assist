//! The history database: one SQLite file on this PC (SPEC.md 6). Every query is
//! parameterized (SPEC.md 8).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::recorder::{BreakOutcome, BreakRow};
use crate::stats::{BreakRec, SpanRec};

/// Schema changes, in order. Index + 1 is the schema version after it runs.
const MIGRATIONS: &[&str] = &[include_str!("../migrations/001_init.sql")];

/// Rows older than this are deleted at startup (SPEC.md 6: one year).
pub const RETENTION_MS: u64 = 365 * 24 * 60 * 60 * 1000;

pub struct Store {
    conn: Connection,
}

#[derive(Debug)]
pub enum OpenError {
    Sql(rusqlite::Error),
    Io(std::io::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Sql(e) => write!(f, "database error: {e}"),
            OpenError::Io(e) => write!(f, "file error: {e}"),
        }
    }
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        OpenError::Sql(e)
    }
}

impl From<std::io::Error> for OpenError {
    fn from(e: std::io::Error) -> Self {
        OpenError::Io(e)
    }
}

fn ms(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn unms(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

fn outcome_from(s: &str) -> Option<BreakOutcome> {
    Some(match s {
        "taken" => BreakOutcome::Taken,
        "snoozed" => BreakOutcome::Snoozed,
        "skipped" => BreakOutcome::Skipped,
        "missed" => BreakOutcome::Missed,
        _ => return None,
    })
}

impl Store {
    /// Opens (or creates) the database at `path`. A file that cannot be read as a database is
    /// renamed to `blink.db.damaged-<time>` and a fresh one is started, so a damaged file can
    /// never stop the app from running.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        match Self::try_open(path) {
            Ok(s) => Ok(s),
            Err(_) if path.exists() => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let aside = PathBuf::from(format!("{}.damaged-{stamp}", path.display()));
                std::fs::rename(path, &aside)?;
                for ext in ["-wal", "-shm"] {
                    let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
                }
                Self::try_open(path)
            }
            Err(e) => Err(e),
        }
    }

    fn try_open(path: &Path) -> Result<Self, OpenError> {
        let conn = Connection::open(path)?;
        let ok: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if ok != "ok" {
            return Err(OpenError::Sql(rusqlite::Error::InvalidQuery));
        }
        Self::setup(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, OpenError> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(conn: Connection) -> Result<Self, OpenError> {
        // WAL with NORMAL sync: safe against app crashes, few disk flushes.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    pub fn schema_version(&self) -> Result<usize, rusqlite::Error> {
        let has_meta: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
            [],
            |r| r.get(0),
        )?;
        if !has_meta {
            return Ok(0);
        }
        let v: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(v.and_then(|v| v.parse().ok()).unwrap_or(0))
    }

    fn migrate(&mut self) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
            [],
        )?;
        let from = self.schema_version()?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(from) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![(i + 1).to_string()],
            )?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn insert_break(&self, b: &BreakRow) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO breaks (due_at, shown_at, ended_at, outcome, held_ms, paused_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                ms(b.due_at),
                b.shown_at.map(ms),
                ms(b.ended_at),
                b.outcome.as_str(),
                ms(b.held_ms),
                ms(b.paused_ms)
            ],
        )?;
        Ok(())
    }

    /// Inserts an active stretch and returns its id.
    pub fn insert_span(&self, start: u64, end: u64) -> Result<i64, rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO active_spans (start_at, end_at) VALUES (?1, ?2)",
            params![ms(start), ms(end.max(start))],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn set_span_end(&self, id: i64, end: u64) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE active_spans SET end_at = MAX(start_at, ?2) WHERE id = ?1",
            params![id, ms(end)],
        )?;
        Ok(())
    }

    /// Deletes rows that ended before `before` (unix ms). Returns how many went.
    pub fn prune(&self, before: u64) -> Result<usize, rusqlite::Error> {
        let b = self.conn.execute(
            "DELETE FROM breaks WHERE ended_at < ?1",
            params![ms(before)],
        )?;
        let s = self.conn.execute(
            "DELETE FROM active_spans WHERE end_at < ?1",
            params![ms(before)],
        )?;
        Ok(b + s)
    }

    /// Breaks that overlap `[from, to)`: due in it, or ended in it.
    pub fn breaks_between(&self, from: u64, to: u64) -> Result<Vec<BreakRec>, rusqlite::Error> {
        let mut st = self.conn.prepare_cached(
            "SELECT due_at, ended_at, outcome FROM breaks
             WHERE due_at < ?2 AND ended_at >= ?1 ORDER BY due_at",
        )?;
        let rows = st.query_map(params![ms(from), ms(to)], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (due, ended, outcome) = row?;
            if let Some(outcome) = outcome_from(&outcome) {
                out.push(BreakRec {
                    due_at: unms(due),
                    ended_at: unms(ended),
                    outcome,
                });
            }
        }
        Ok(out)
    }

    /// Active stretches that overlap `[from, to)`, with their ids.
    pub fn spans_between(
        &self,
        from: u64,
        to: u64,
    ) -> Result<Vec<(i64, SpanRec)>, rusqlite::Error> {
        let mut st = self.conn.prepare_cached(
            "SELECT id, start_at, end_at FROM active_spans
             WHERE start_at < ?2 AND end_at >= ?1 ORDER BY start_at",
        )?;
        let rows = st.query_map(params![ms(from), ms(to)], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                SpanRec {
                    start: unms(r.get(1)?),
                    end: unms(r.get(2)?),
                },
            ))
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(due: u64, outcome: BreakOutcome) -> BreakRow {
        BreakRow {
            due_at: due,
            shown_at: Some(due + 1),
            ended_at: due + 20_000,
            outcome,
            held_ms: 0,
            paused_ms: 750,
        }
    }

    #[test]
    fn creates_the_schema_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("BlinkAssist").join("blink.db");
        let s = Store::open(&path).unwrap();
        assert_eq!(s.schema_version().unwrap(), MIGRATIONS.len());
        s.insert_break(&row(1_000, BreakOutcome::Taken)).unwrap();
        drop(s);
        // Opening again keeps the data and runs no migration twice.
        let s = Store::open(&path).unwrap();
        assert_eq!(s.schema_version().unwrap(), MIGRATIONS.len());
        assert_eq!(s.breaks_between(0, 100_000).unwrap().len(), 1);
    }

    #[test]
    fn uses_wal_mode() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(&dir.path().join("blink.db")).unwrap();
        let mode: String = s
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_a_fresh_one_started() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blink.db");
        std::fs::write(
            &path,
            b"this is not a database, just some text that was here",
        )
        .unwrap();
        let s = Store::open(&path).unwrap();
        assert_eq!(s.schema_version().unwrap(), MIGRATIONS.len());
        let aside: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".damaged-"))
            .collect();
        assert_eq!(aside.len(), 1);
    }

    #[test]
    fn stores_and_reads_breaks_in_a_range() {
        let s = Store::open_in_memory().unwrap();
        s.insert_break(&row(1_000, BreakOutcome::Taken)).unwrap();
        s.insert_break(&row(50_000, BreakOutcome::Skipped)).unwrap();
        s.insert_break(&row(90_000, BreakOutcome::Missed)).unwrap();
        let got = s.breaks_between(40_000, 80_000).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].outcome, BreakOutcome::Skipped);
        // A break that ended inside the range counts too (it started just before).
        assert_eq!(s.breaks_between(10_000, 30_000).unwrap().len(), 1);
    }

    #[test]
    fn the_schema_rejects_bad_rows() {
        let s = Store::open_in_memory().unwrap();
        let bad = s.conn.execute(
            "INSERT INTO breaks (due_at, ended_at, outcome) VALUES (1, 2, 'lol')",
            [],
        );
        assert!(bad.is_err());
        let bad = s.conn.execute(
            "INSERT INTO active_spans (start_at, end_at) VALUES (10, 5)",
            [],
        );
        assert!(bad.is_err());
    }

    #[test]
    fn spans_grow_and_never_end_before_they_start() {
        let s = Store::open_in_memory().unwrap();
        let id = s.insert_span(1_000, 1_000).unwrap();
        s.set_span_end(id, 61_000).unwrap();
        s.set_span_end(id, 500).unwrap();
        let spans = s.spans_between(0, 100_000).unwrap();
        assert_eq!(
            spans,
            [(
                id,
                SpanRec {
                    start: 1_000,
                    end: 1_000
                }
            )]
        );
        s.set_span_end(id, 61_000).unwrap();
        assert_eq!(s.spans_between(0, 100_000).unwrap()[0].1.end, 61_000);
        assert!(s.spans_between(70_000, 100_000).unwrap().is_empty());
    }

    #[test]
    fn prune_deletes_only_old_rows() {
        let s = Store::open_in_memory().unwrap();
        s.insert_break(&row(1_000, BreakOutcome::Taken)).unwrap();
        s.insert_break(&row(10_000_000, BreakOutcome::Taken))
            .unwrap();
        s.insert_span(1_000, 2_000).unwrap();
        s.insert_span(10_000_000, 10_000_500).unwrap();
        assert_eq!(s.prune(5_000_000).unwrap(), 2);
        assert_eq!(s.breaks_between(0, u64::MAX / 2).unwrap().len(), 1);
        assert_eq!(s.spans_between(0, u64::MAX / 2).unwrap().len(), 1);
    }
}
