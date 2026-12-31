use super::transactions::insert_tx_with_id;
use super::{e, lock};
use crate::models::{Expense, InventoryItem, Party, Transaction, TrashEntry};
use crate::Db;
use rusqlite::{params, Connection, OptionalExtension};

const TRASH_SELECT: &str =
    "SELECT id, type, name, info, data_json, tx_json, deleted_at, cleared_at FROM trash";

fn row_entry(r: &rusqlite::Row) -> rusqlite::Result<TrashEntry> {
    let data_json: String = r.get(4)?;
    let tx_json: Option<String> = r.get(5)?;
    let data: serde_json::Value =
        serde_json::from_str(&data_json).unwrap_or(serde_json::Value::Null);
    let tx: Option<Vec<Transaction>> = tx_json
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| serde_json::from_str(s).ok());
    Ok(TrashEntry {
        id: r.get(0)?,
        kind: r.get(1)?,
        name: r.get(2)?,
        info: r.get(3)?,
        data,
        tx,
        at: r.get(6)?,
        cleared_at: r.get(7)?,
    })
}

/// Uncleared deleted records (shown in the Deleted Records page, restorable).
pub(crate) fn load_trash(conn: &Connection) -> rusqlite::Result<Vec<TrashEntry>> {
    let mut stmt = conn.prepare(&format!(
        "{TRASH_SELECT} WHERE cleared_at IS NULL ORDER BY id DESC"
    ))?;
    let rows = stmt.query_map([], row_entry)?;
    rows.collect()
}

/// All deleted records, both uncleared and cleared (for the CSV export).
pub(crate) fn load_trash_all(conn: &Connection) -> rusqlite::Result<Vec<TrashEntry>> {
    let mut stmt = conn.prepare(&format!(
        "{TRASH_SELECT} ORDER BY (cleared_at IS NOT NULL) ASC, COALESCE(cleared_at, deleted_at) DESC, id DESC"
    ))?;
    let rows = stmt.query_map([], row_entry)?;
    rows.collect()
}

#[tauri::command]
pub fn list_trash(db: tauri::State<'_, Db>) -> Result<Vec<TrashEntry>, String> {
    let conn = lock(&db)?;
    load_trash(&conn).map_err(e)
}

/// Both uncleared and cleared deleted records, including `clearedAt` timestamps.
#[tauri::command]
pub fn list_trash_all(db: tauri::State<'_, Db>) -> Result<Vec<TrashEntry>, String> {
    let conn = lock(&db)?;
    load_trash_all(&conn).map_err(e)
}

/// Clears one deleted record: removes it from the restorable list with a timestamp,
/// keeping the snapshot in the archive for the CSV export.
#[tauri::command]
pub fn clear_trash(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let conn = lock(&db)?;
    let changed = conn
        .execute(
            "UPDATE trash SET cleared_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id = ?1 AND cleared_at IS NULL",
            params![id],
        )
        .map_err(e)?;
    if changed == 0 {
        return Err("Deleted record not found".into());
    }
    Ok(())
}

/// Clears every currently uncleared deleted record with the same timestamp.
/// Returns how many records were cleared.
#[tauri::command]
pub fn clear_all_trash(db: tauri::State<'_, Db>) -> Result<usize, String> {
    let conn = lock(&db)?;
    conn.execute(
        "UPDATE trash SET cleared_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE cleared_at IS NULL",
        [],
    )
    .map_err(e)
}

/// Restores a deleted record with its original id. For a Customer/Supplier the whole
/// ledger snapshot is restored too. Mirrors the original Deleted Records restore rules:
/// a transaction can only come back once its party exists again.
#[tauri::command]
pub fn restore_trash(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;

    let row = dbtx
        .query_row(
            "SELECT type, name, data_json, tx_json FROM trash WHERE id = ?1 AND cleared_at IS NULL",
            params![id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(e)?;
    let (kind, name, data_json, tx_json) =
        row.ok_or_else(|| "Deleted record not found".to_string())?;

    match kind.as_str() {
        "Transaction" => {
            let t: Transaction = serde_json::from_str(&data_json)
                .map_err(|_| "Deleted transaction is damaged".to_string())?;
            if t.pid != "cwalk"
                && super::parties::get_party_row(&dbtx, &t.pid)
                    .map_err(e)?
                    .is_none()
            {
                return Err(format!("Restore {} first", name));
            }
            let exists: bool = dbtx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM transactions WHERE id = ?1)",
                    params![t.id],
                    |r| r.get(0),
                )
                .map_err(e)?;
            if exists {
                return Err("This transaction already exists".into());
            }
            insert_tx_with_id(&dbtx, &t).map_err(e)?;
        }
        "Customer" | "Supplier" => {
            let p: Party = serde_json::from_str(&data_json)
                .map_err(|_| "Deleted record is damaged".to_string())?;
            let exists: bool = dbtx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM parties WHERE id = ?1)",
                    params![p.id],
                    |r| r.get(0),
                )
                .map_err(e)?;
            if exists {
                return Err("This record already exists".into());
            }
            let ptype = if kind == "Customer" { "c" } else { "s" };
            dbtx.execute(
                "INSERT INTO parties (id, type, name, company, mobile, email, product, gst, addr, notes, credit_limit, created)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    p.id, ptype, p.name, p.company, p.mobile, p.email, p.product, p.gst, p.addr,
                    p.notes, p.limit, p.created
                ],
            )
            .map_err(e)?;

            if let Some(tj) = tx_json {
                if !tj.trim().is_empty() {
                    let txs: Vec<Transaction> = serde_json::from_str(&tj)
                        .map_err(|_| "Deleted ledger is damaged".to_string())?;
                    for t in &txs {
                        let exists: bool = dbtx
                            .query_row(
                                "SELECT EXISTS(SELECT 1 FROM transactions WHERE id = ?1)",
                                params![t.id],
                                |r| r.get(0),
                            )
                            .map_err(e)?;
                        if !exists {
                            insert_tx_with_id(&dbtx, t).map_err(e)?;
                        }
                    }
                }
            }
        }
        "Item" => {
            let it: InventoryItem = serde_json::from_str(&data_json)
                .map_err(|_| "Deleted item is damaged".to_string())?;
            let exists: bool = dbtx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE id = ?1)",
                    params![it.id],
                    |r| r.get(0),
                )
                .map_err(e)?;
            if exists {
                return Err("This item already exists".into());
            }
            dbtx.execute(
                "INSERT INTO inventory_items (id, name, stock, price, min_stock) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![it.id, it.name, it.stock, it.price, it.min_stock],
            )
            .map_err(e)?;
        }
        "Expense" => {
            let x: Expense = serde_json::from_str(&data_json)
                .map_err(|_| "Deleted expense is damaged".to_string())?;
            let exists: bool = dbtx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM expenses WHERE id = ?1)",
                    params![x.id],
                    |r| r.get(0),
                )
                .map_err(e)?;
            if exists {
                return Err("This expense already exists".into());
            }
            dbtx.execute(
                "INSERT INTO expenses (id, title, amt, cat, date, mode) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![x.id, x.title, x.amt, x.cat, x.date, x.mode],
            )
            .map_err(e)?;
        }
        _ => return Err("Unknown deleted record type".into()),
    }

    dbtx.execute("DELETE FROM trash WHERE id = ?1", params![id])
        .map_err(e)?;
    dbtx.commit().map_err(e)?;
    Ok(())
}

/// Permanently removes an entry from Deleted Records (it can no longer be restored).
#[tauri::command]
pub fn purge_trash(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let conn = lock(&db)?;
    conn.execute("DELETE FROM trash WHERE id = ?1", params![id])
        .map_err(e)?;
    Ok(())
}
