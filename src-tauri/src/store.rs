//! The history database: one SQLite file on this PC (SPEC.md 6). Every query is
//! parameterized (SPEC.md 8).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::config::DbConfig;
use rusqlite::{params, Connection, ErrorCode, OptionalExtension};

use crate::recorder::{BreakOutcome, BreakRow};
use crate::stats::{BreakRec, SpanRec};

/// Schema changes, in order. Index + 1 is the schema version after it runs.
/// Settings keys of what was earned from history (`progress.rs`), deleted with it.
pub const EARLIER_TAKEN_KEY: &str = "earlier_taken";
pub const KEPT_PROGRESS_KEY: &str = "progress";

const MIGRATIONS: &[&str] = &[include_str!("../migrations/001_init.sql")];

/// Rows older than this are deleted at startup (SPEC.md 6: one year).
#[cfg(test)]
pub const RETENTION_MS: u64 = 365 * 24 * 60 * 60 * 1000;

pub struct Store {
    conn: Connection,
    /// The file, so Delete can also remove copies set aside as damaged. None in memory.
    path: Option<PathBuf>,
}

#[derive(Debug)]
pub enum OpenError {
    Sql(rusqlite::Error),
    Io(std::io::Error),
    /// Made by a newer version of the app, or holding parts this app never creates
    /// (triggers, views): left untouched, and history is off this session.
    Unexpected(&'static str),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Sql(e) => write!(f, "database error: {e}"),
            OpenError::Io(e) => write!(f, "file error: {e}"),
            OpenError::Unexpected(why) => write!(f, "file not used: {why}"),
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

enum Check {
    Damaged,
    Failed(OpenError),
}

fn is_damage(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

/// Renames a damaged database and its journal files aside, all with the same suffix.
fn set_aside(path: &Path) -> std::io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let base = path.display().to_string();
    std::fs::rename(path, format!("{base}.damaged-{stamp}"))?;
    for ext in ["-wal", "-shm"] {
        let from = format!("{base}{ext}");
        if Path::new(&from).exists() {
            std::fs::rename(&from, format!("{base}.damaged-{stamp}{ext}"))?;
        }
    }
    Ok(())
}

/// Removes `blink.db.damaged-*` files next to `path`. Best effort: a file in use stays.
fn remove_damaged_copies(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let prefix = format!("{}.damaged-", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// A file edited by something else can't hide code in the schema or rewrite it. Set on
/// every connection before it reads anything.
fn harden(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    Ok(())
}

impl Store {
    /// Opens (or creates) the database at `path`. Only a file SQLite reports as not a
    /// database or as corrupt is set aside (renamed to `blink.db.damaged-<time>`, with its
    /// `-wal` and `-shm`, never deleted) so a fresh one can start. Any other failure (a
    /// lock held by a virus scanner, a full disk, no permission) returns an error and the
    /// app runs this session without history, leaving the file as it is.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = match Self::check(path) {
            Ok(conn) => conn,
            Err(Check::Damaged) => {
                set_aside(path)?;
                Connection::open(path)?
            }
            Err(Check::Failed(e)) => return Err(e),
        };
        let mut store = Self::setup(conn)?;
        store.path = Some(path.to_path_buf());
        Ok(store)
    }

    fn check(path: &Path) -> Result<Connection, Check> {
        let conn = Connection::open(path).map_err(|e| Check::Failed(e.into()))?;
        // Before the first look: quick_check already runs the schema's CHECK rules.
        harden(&conn).map_err(|e| Check::Failed(e.into()))?;
        // On `Err` the connection is dropped on return, closing the file before any rename.
        match conn.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)) {
            Ok(ok) if ok == "ok" => Ok(conn),
            Ok(_) => Err(Check::Damaged),
            Err(e) if is_damage(&e) => Err(Check::Damaged),
            Err(e) => Err(Check::Failed(e.into())),
        }
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, OpenError> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(conn: Connection) -> Result<Self, OpenError> {
        harden(&conn)?;
        let mut store = Self { conn, path: None };
        store.refuse_unexpected()?;
        let conn = &store.conn;
        // WAL with NORMAL sync: safe against app crashes, few disk flushes.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        // Deleted rows are overwritten with zeros, not just marked free.
        conn.pragma_update(None, "secure_delete", "ON")?;
        // The log is emptied after deletes; this also caps what it keeps between them.
        conn.pragma_update(None, "journal_size_limit", 4 * 1024 * 1024)?;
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

    /// Refuses a file this version did not make, before anything is written to it.
    fn refuse_unexpected(&self) -> Result<(), OpenError> {
        let extra: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type IN ('trigger', 'view'))",
            [],
            |r| r.get(0),
        )?;
        if extra {
            return Err(OpenError::Unexpected("it has triggers or views"));
        }
        if self.schema_version()? > MIGRATIONS.len() {
            return Err(OpenError::Unexpected("a newer version of the app made it"));
        }
        Ok(())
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
            // Never moves an end back (the clock may have been set back).
            "UPDATE active_spans SET end_at = MAX(end_at, ?2) WHERE id = ?1",
            params![id, ms(end)],
        )?;
        Ok(())
    }

    /// The newest time stored, if any.
    pub fn newest_ms(&self) -> Result<Option<u64>, rusqlite::Error> {
        let v: Option<i64> = self.conn.query_row(
            "SELECT MAX(m) FROM (SELECT MAX(ended_at) AS m FROM breaks
                                 UNION ALL SELECT MAX(end_at) FROM active_spans)",
            [],
            |r| r.get(0),
        )?;
        Ok(v.map(unms))
    }

    /// Deletes rows older than the retention. The cutoff counts back from the newest row
    /// when the clock reads later than that, so a clock that is wrong at startup (a year
    /// ahead before time sync) cannot wipe the history.
    pub fn prune_old(&self, now: u64, keep_ms: u64) -> Result<usize, rusqlite::Error> {
        let reference = self.newest_ms()?.map_or(now, |n| n.min(now));
        let gone = self.prune(reference.saturating_sub(keep_ms))?;
        if gone > 0 {
            // The old pages are zeroed in the file; empty the log too, which still holds them.
            self.checkpoint()?;
        }
        Ok(gone)
    }

    /// Moves the write-ahead log into the main file, e.g. on quit, so the file on disk is
    /// complete on its own.
    pub fn checkpoint(&self) -> Result<(), rusqlite::Error> {
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
    }

    /// Deletes rows that ended before `before` (unix ms). Returns how many went. The breaks
    /// taken among them are added to the count of earlier ones, for badges and totals.
    pub fn prune(&self, before: u64) -> Result<usize, rusqlite::Error> {
        // One transaction, so a break is never counted without being deleted, or the reverse.
        let tx = self.conn.unchecked_transaction()?;
        let taken: i64 = tx.query_row(
            "SELECT COUNT(*) FROM breaks WHERE ended_at < ?1 AND outcome = ?2",
            params![ms(before), BreakOutcome::Taken.as_str()],
            |r| r.get(0),
        )?;
        if taken > 0 {
            let total = self
                .earlier_taken()?
                .saturating_add(u32::try_from(taken).unwrap_or(u32::MAX));
            self.set_setting(EARLIER_TAKEN_KEY, &total.to_string())?;
        }
        let b = tx.execute(
            "DELETE FROM breaks WHERE ended_at < ?1",
            params![ms(before)],
        )?;
        let s = tx.execute(
            "DELETE FROM active_spans WHERE end_at < ?1",
            params![ms(before)],
        )?;
        tx.commit()?;
        Ok(b + s)
    }

    /// Breaks taken in history that has since been pruned.
    pub fn earlier_taken(&self) -> Result<u32, rusqlite::Error> {
        Ok(self
            .setting(EARLIER_TAKEN_KEY)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }

    /// A saved setting's value (SPEC.md 6: a JSON value per key).
    pub fn setting(&self, key: &str) -> Result<Option<String>, rusqlite::Error> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Deletes every break and stretch of screen time, then rewrites the file so the
    /// deleted rows are gone from the disk too, not just marked free. Settings stay; what was
    /// earned from the history (badges, best streak) goes.
    /// Copies of the file once set aside as damaged hold old history too, so they go.
    pub fn delete_history(&mut self) -> Result<(), rusqlite::Error> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM breaks", [])?;
        tx.execute("DELETE FROM active_spans", [])?;
        // What was earned from that history goes with it.
        tx.execute(
            "DELETE FROM settings WHERE key IN (?1, ?2)",
            params![EARLIER_TAKEN_KEY, KEPT_PROGRESS_KEY],
        )?;
        tx.commit()?;
        // In WAL mode VACUUM writes the rebuilt file into the journal, so fold the journal
        // into the main file afterwards, and empty it.
        self.conn.execute_batch("VACUUM")?;
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        if let Some(path) = &self.path {
            remove_damaged_copies(path);
        }
        Ok(())
    }

    /// Every break, oldest first, for the CSV export.
    pub fn all_breaks(&self) -> Result<Vec<BreakRow>, rusqlite::Error> {
        let mut st = self.conn.prepare(
            "SELECT due_at, shown_at, ended_at, outcome, held_ms, paused_ms
             FROM breaks ORDER BY due_at",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (due, shown, ended, outcome, held, paused) = row?;
            if let Some(outcome) = outcome_from(&outcome) {
                out.push(BreakRow {
                    due_at: unms(due),
                    shown_at: shown.map(unms),
                    ended_at: unms(ended),
                    outcome,
                    held_ms: unms(held),
                    paused_ms: unms(paused),
                });
            }
        }
        Ok(out)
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
    fn a_tampered_or_newer_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blink.db");
        drop(Store::open(&path).unwrap());
        // Something else plants a trigger in the schema.
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("CREATE TRIGGER t AFTER INSERT ON breaks BEGIN DELETE FROM spans; END;")
            .unwrap();
        drop(raw);
        assert!(matches!(Store::open(&path), Err(OpenError::Unexpected(_))));
        // Still there: nothing was set aside or rewritten.
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(
            "DROP TRIGGER t; UPDATE meta SET value = '99' WHERE key = 'schema_version';",
        )
        .unwrap();
        drop(raw);
        assert!(matches!(Store::open(&path), Err(OpenError::Unexpected(_))));
    }

    #[test]
    fn the_schema_cannot_be_rewritten_through_the_apps_connection() {
        let s = Store::open_in_memory().unwrap();
        let _ = s.conn.execute_batch("PRAGMA writable_schema = ON;");
        assert!(s
            .conn
            .execute(
                "UPDATE sqlite_master SET sql = 'x' WHERE name = 'breaks'",
                []
            )
            .is_err());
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
    fn set_aside_keeps_the_journal_files_too() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blink.db");
        for name in ["blink.db", "blink.db-wal", "blink.db-shm"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        set_aside(&path).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|n| n.contains(".damaged-")), "{names:?}");
        assert!(
            names[1].ends_with("-shm") && names[2].ends_with("-wal"),
            "{names:?}"
        );
    }

    #[test]
    fn a_locked_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blink.db");
        let first = Store::open(&path).unwrap();
        first
            .insert_break(&row(1_000, BreakOutcome::Taken))
            .unwrap();
        drop(first);
        // Another program holds the file locked past the busy timeout.
        let other = Connection::open(&path).unwrap();
        other
            .execute_batch(
                "PRAGMA locking_mode = EXCLUSIVE;
                 BEGIN EXCLUSIVE; INSERT INTO meta VALUES ('lock', 'x'); COMMIT;",
            )
            .unwrap();
        assert!(Store::open(&path).is_err());
        drop(other);
        // Once the lock is gone the data is all there: nothing was set aside.
        let s = Store::open(&path).unwrap();
        assert_eq!(s.breaks_between(0, 100_000).unwrap().len(), 1);
        let aside = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains(".damaged-"));
        assert!(!aside);
    }

    #[test]
    fn a_clock_far_ahead_does_not_prune_recent_rows() {
        let s = Store::open_in_memory().unwrap();
        s.insert_break(&row(10_000_000, BreakOutcome::Taken))
            .unwrap();
        // The clock reads two years after the newest row.
        assert_eq!(
            s.prune_old(10_000_000 + 2 * RETENTION_MS, RETENTION_MS)
                .unwrap(),
            0
        );
        assert_eq!(s.breaks_between(0, u64::MAX / 2).unwrap().len(), 1);
        // A row more than a year older than the newest one still goes.
        s.insert_break(&row(
            10_000_000 + RETENTION_MS + 60_000,
            BreakOutcome::Taken,
        ))
        .unwrap();
        assert_eq!(
            s.prune_old(10_000_000 + 2 * RETENTION_MS, RETENTION_MS)
                .unwrap(),
            1
        );
    }

    #[test]
    fn checkpoint_runs() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(&dir.path().join("blink.db")).unwrap();
        s.insert_break(&row(1_000, BreakOutcome::Taken)).unwrap();
        s.checkpoint().unwrap();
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
    fn spans_grow_and_never_shrink() {
        let s = Store::open_in_memory().unwrap();
        let id = s.insert_span(1_000, 1_000).unwrap();
        s.set_span_end(id, 61_000).unwrap();
        // A clock set back cannot shorten a saved stretch.
        s.set_span_end(id, 500).unwrap();
        let spans = s.spans_between(0, 100_000).unwrap();
        assert_eq!(
            spans[0],
            (
                id,
                SpanRec {
                    start: 1_000,
                    end: 61_000
                }
            )
        );
        assert!(s.spans_between(70_000, 100_000).unwrap().is_empty());
    }

    #[test]
    fn settings_are_saved_by_key() {
        let s = Store::open_in_memory().unwrap();
        assert_eq!(s.setting("app").unwrap(), None);
        s.set_setting("app", "{\"a\":1}").unwrap();
        s.set_setting("app", "{\"a\":2}").unwrap();
        assert_eq!(s.setting("app").unwrap().as_deref(), Some("{\"a\":2}"));
    }

    #[test]
    fn delete_history_removes_rows_and_keeps_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(&dir.path().join("blink.db")).unwrap();
        s.insert_break(&row(1_000, BreakOutcome::Taken)).unwrap();
        s.insert_span(1_000, 2_000).unwrap();
        s.set_setting("app", "{}").unwrap();
        s.delete_history().unwrap();
        assert!(s.all_breaks().unwrap().is_empty());
        assert!(s.spans_between(0, u64::MAX / 2).unwrap().is_empty());
        assert_eq!(s.setting("app").unwrap().as_deref(), Some("{}"));
    }

    #[test]
    fn deleted_history_is_gone_from_the_files_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blink.db");
        std::fs::write(dir.path().join("blink.db.damaged-1"), b"old").unwrap();
        std::fs::write(dir.path().join("blink.db.damaged-1-wal"), b"old").unwrap();
        std::fs::write(dir.path().join("other.txt"), b"keep").unwrap();
        let mut s = Store::open(&path).unwrap();
        // A value easy to find in the raw bytes: 0x0123456789ABCDEF, little and big endian.
        let marker: i64 = 0x0123_4567_89AB_CDEF;
        for i in 0..500 {
            s.insert_break(&BreakRow {
                held_ms: marker as u64,
                ..row(1_000 + i, BreakOutcome::Taken)
            })
            .unwrap();
        }
        s.checkpoint().unwrap();
        s.delete_history().unwrap();
        let be = marker.to_be_bytes();
        for name in ["blink.db", "blink.db-wal"] {
            let bytes = std::fs::read(dir.path().join(name)).unwrap_or_default();
            assert!(
                !bytes.windows(8).any(|w| w == be),
                "{name} still holds a row"
            );
        }
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert!(!names.iter().any(|n| n.contains("damaged")), "{names:?}");
        assert!(names.contains(&"other.txt".to_string()));
    }

    #[test]
    fn all_breaks_keep_every_field() {
        let s = Store::open_in_memory().unwrap();
        let r = row(1_000, BreakOutcome::Snoozed);
        s.insert_break(&r).unwrap();
        assert_eq!(s.all_breaks().unwrap(), [r]);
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
        // The pruned taken break is remembered, and pruning again doesn't count it twice.
        assert_eq!(s.earlier_taken().unwrap(), 1);
        s.prune(5_000_000).unwrap();
        assert_eq!(s.earlier_taken().unwrap(), 1);
    }

    #[test]
    fn deleting_history_forgets_what_it_earned() {
        let mut s = Store::open_in_memory().unwrap();
        s.set_setting(EARLIER_TAKEN_KEY, "40").unwrap();
        s.set_setting(KEPT_PROGRESS_KEY, "{}").unwrap();
        s.delete_history().unwrap();
        assert_eq!(s.earlier_taken().unwrap(), 0);
        assert_eq!(s.setting(KEPT_PROGRESS_KEY).unwrap(), None);
    }
}
