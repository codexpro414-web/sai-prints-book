use super::{e, lock};
use crate::Db;
use crate::models::Bootstrap;
use rusqlite::Connection;

/// Loads everything the frontend needs in one call (the JS `st` cache + rate list).
pub(crate) fn build_bootstrap(conn: &Connection) -> rusqlite::Result<Bootstrap> {
    let mut rate_stmt = conn.prepare("SELECT code, name, rate FROM rate_items ORDER BY id ASC")?;
    let rates: Vec<(String, String, f64)> = rate_stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(Bootstrap {
        cust: super::parties::load_parties(conn, "c")?,
        supp: super::parties::load_parties(conn, "s")?,
        tx: super::transactions::load_transactions(conn)?,
        items: super::inventory::load_items(conn)?,
        exp: super::expenses::load_expenses(conn)?,
        staff: super::staff::load_staff(conn)?,
        notif: super::notifications::load_notifications(conn)?,
        trash: super::trash::load_trash(conn)?,
        settings: super::settings::load_settings(conn)?,
        rem: super::settings::load_reminders(conn)?,
        rates,
    })
}

#[tauri::command]
pub fn bootstrap(db: tauri::State<'_, Db>) -> Result<Bootstrap, String> {
    let conn = lock(&db)?;
    build_bootstrap(&conn).map_err(e)
}

/// Clears every business record and resets settings to defaults.
/// Keeps the schema, the seeded rate list and the database file itself.
#[tauri::command]
pub fn reset_all(db: tauri::State<'_, Db>) -> Result<(), String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;
    for table in [
        "transaction_items",
        "transactions",
        "parties",
        "inventory_items",
        "expenses",
        "staff",
        "notifications",
        "reminders",
        "trash",
    ] {
        dbtx.execute(&format!("DELETE FROM {table}"), []).map_err(e)?;
    }
    dbtx.execute(
        "DELETE FROM sqlite_sequence
         WHERE name IN ('transactions','inventory_items','expenses','staff','notifications','trash')",
        [],
    )
    .map_err(e)?;
    dbtx.execute(
        "UPDATE settings
         SET biz = 'Sai Prints', owner = '', phone = '', gst = '', addr = '', cur = 'INR',
             open_cash = 0, remind = 1, wa = 1, updated_at = datetime('now')
         WHERE id = 1",
        [],
    )
    .map_err(e)?;
    dbtx.commit().map_err(e)?;
    Ok(())
}

/// Full path of the SQLite database file (shown in Settings / diagnostics).
#[tauri::command]
pub fn db_path(db: tauri::State<'_, Db>) -> String {
    db.1.to_string_lossy().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_database_and_seeds_once() {
        let path = std::env::temp_dir().join(format!(
            "sai-prints-test-{}-{}.db",
            std::process::id(),
            crate::db::now_millis()
        ));
        {
            let conn = crate::db::open(&path).expect("open + schema + seed");
            let b = build_bootstrap(&conn).expect("bootstrap");
            assert_eq!(b.rates.len(), 91);
            assert_eq!(b.settings.biz, "Sai Prints");
            assert_eq!(b.settings.cur, "INR");
            assert!(b.settings.remind && b.settings.wa);
            assert!(b.cust.is_empty() && b.supp.is_empty() && b.tx.is_empty());
            // duplicate code 314 is preserved from the source UI
            assert_eq!(b.rates.iter().filter(|r| r.0 == "314").count(), 2);
        }
        // Re-opening an existing database must not re-seed or duplicate rates.
        {
            let conn = crate::db::open(&path).expect("reopen");
            let b = build_bootstrap(&conn).expect("bootstrap again");
            assert_eq!(b.rates.len(), 91);
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }
}
