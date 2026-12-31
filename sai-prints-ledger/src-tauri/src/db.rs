use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

/// Opens (creating if needed) the SQLite database, applies the schema and
/// seeds default settings + the 91 printing rates on first launch.
pub fn open(path: &Path) -> Result<Connection, Box<dyn std::error::Error>> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")?;
    // journal_mode returns a row, so it cannot go through execute_batch.
    let _mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    conn.execute_batch(include_str!("schema.sql"))?;
    migrate(&conn)?;
    seed(&mut conn)?;
    Ok(conn)
}

/// Applies lightweight in-place migrations for databases created by older builds.
fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    // v2: trash.cleared_at (cleared records are archived for the CSV export history)
    let mut stmt = conn.prepare("PRAGMA table_info(trash)")?;
    let columns: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);
    if !columns.iter().any(|c| c == "cleared_at") {
        conn.execute_batch("ALTER TABLE trash ADD COLUMN cleared_at TEXT;")?;
    }
    Ok(())
}

fn seed(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute("INSERT OR IGNORE INTO settings (id) VALUES (1)", [])?;

    let seeded: Option<String> = tx
        .query_row(
            "SELECT value FROM meta WHERE key = 'rates_seeded'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if seeded.is_none() {
        let count: i64 = tx.query_row("SELECT COUNT(*) FROM rate_items", [], |r| r.get(0))?;
        if count == 0 {
            let mut stmt =
                tx.prepare("INSERT INTO rate_items (code, name, rate) VALUES (?1, ?2, ?3)")?;
            for (code, name, rate) in crate::rates_seed::RATES {
                stmt.execute(params![code, name, rate])?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('rates_seeded', '1')",
            [],
        )?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('schema_version', '2')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn today_local(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT date('now','localtime')", [], |r| r.get(0))
}

pub fn now_time_local(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT strftime('%H:%M','now','localtime')", [], |r| r.get(0))
}

pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
