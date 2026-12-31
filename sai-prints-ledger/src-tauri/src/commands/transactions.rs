use super::{e, lock, valid_mode};
use crate::db;
use crate::format;
use crate::models::{Transaction, TxInput, TxItem};
use crate::Db;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;

const TX_COLS: &str = "id, party_id, kind, amt, pend, sale, date, time, mode, bill, note";

fn map_tx(row: &rusqlite::Row<'_>) -> rusqlite::Result<Transaction> {
    let sale_int: Option<i64> = row.get(5)?;
    Ok(Transaction {
        id: row.get(0)?,
        pid: row.get(1)?,
        kind: row.get(2)?,
        amt: row.get(3)?,
        pend: row.get(4)?,
        sale: sale_int.map(|v| v != 0),
        date: row.get(6)?,
        time: row.get(7)?,
        items: Vec::new(),
        mode: row.get(8)?,
        bill: row.get(9)?,
        note: row.get(10)?,
    })
}

/// Mirrors JS isSale(x) = x.sale ?? !!x.items?.length
pub(crate) fn is_sale(t: &Transaction) -> bool {
    t.sale.unwrap_or(!t.items.is_empty())
}

/// Mirrors JS due(x): gave -> +amt, credit sale -> pending, otherwise -> -amt.
pub(crate) fn due(t: &Transaction) -> f64 {
    if t.kind == "gave" {
        t.amt
    } else if is_sale(t) {
        t.pend
    } else {
        -t.amt
    }
}

fn attach_items(conn: &Connection, txs: &mut [Transaction]) -> rusqlite::Result<()> {
    if txs.is_empty() {
        return Ok(());
    }
    let mut by_tx: HashMap<i64, Vec<TxItem>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT tx_id, code, name, rate, qty FROM transaction_items ORDER BY tx_id, line_no",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        by_tx.entry(r.get(0)?).or_default().push(TxItem {
            code: r.get(1)?,
            name: r.get(2)?,
            rate: r.get(3)?,
            qty: r.get(4)?,
        });
    }
    for t in txs.iter_mut() {
        if let Some(items) = by_tx.remove(&t.id) {
            t.items = items;
        }
    }
    Ok(())
}

/// All transactions, newest first (same order as JS newest()).
pub(crate) fn load_transactions(conn: &Connection) -> rusqlite::Result<Vec<Transaction>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {TX_COLS} FROM transactions ORDER BY date DESC, time DESC, id DESC"
    ))?;
    let mut txs: Vec<Transaction> = stmt
        .query_map([], map_tx)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    attach_items(conn, &mut txs)?;
    Ok(txs)
}

/// A party's ledger in insertion order (used for delete snapshots).
pub(crate) fn load_transactions_for_party(
    conn: &Connection,
    party_id: &str,
) -> rusqlite::Result<Vec<Transaction>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {TX_COLS} FROM transactions WHERE party_id = ?1 ORDER BY id ASC"
    ))?;
    let mut txs: Vec<Transaction> = stmt
        .query_map(params![party_id], map_tx)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    attach_items(conn, &mut txs)?;
    Ok(txs)
}

pub(crate) fn load_transaction(conn: &Connection, id: i64) -> rusqlite::Result<Option<Transaction>> {
    let mut one: Vec<Transaction> = conn
        .query_row(
            &format!("SELECT {TX_COLS} FROM transactions WHERE id = ?1"),
            params![id],
            map_tx,
        )
        .optional()?
        .into_iter()
        .collect();
    attach_items(conn, &mut one)?;
    Ok(one.pop())
}

/// Re-inserts a transaction with its original id (used by trash restore).
pub(crate) fn insert_tx_with_id(conn: &Connection, t: &Transaction) -> rusqlite::Result<()> {
    let sale_int: Option<i64> = t.sale.map(|b| if b { 1 } else { 0 });
    conn.execute(
        "INSERT INTO transactions (id, party_id, kind, amt, pend, sale, date, time, mode, bill, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            t.id, t.pid, t.kind, t.amt, t.pend, sale_int, t.date, t.time, t.mode, t.bill, t.note
        ],
    )?;
    for (i, item) in t.items.iter().enumerate() {
        conn.execute(
            "INSERT INTO transaction_items (tx_id, line_no, code, name, rate, qty)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![t.id, i as i64, item.code, item.name, item.rate, item.qty],
        )?;
    }
    Ok(())
}

#[tauri::command]
pub fn list_transactions(db: tauri::State<'_, Db>) -> Result<Vec<Transaction>, String> {
    let conn = lock(&db)?;
    load_transactions(&conn).map_err(e)
}

#[tauri::command]
pub fn get_transaction(db: tauri::State<'_, Db>, id: i64) -> Result<Transaction, String> {
    let conn = lock(&db)?;
    load_transaction(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Transaction not found".to_string())
}

/// Creates or updates a transaction (when `input.id` is set) in one atomic step:
/// resolves / auto-creates the party, updates party mobile & company like the form does,
/// replaces bill line items and records a "Payment received" notification for new receipts.
#[tauri::command]
pub fn save_transaction(db: tauri::State<'_, Db>, input: TxInput) -> Result<Transaction, String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;

    // ---------- basic validation
    if input.kind != "got" && input.kind != "gave" {
        return Err("Invalid transaction type".into());
    }
    if !valid_mode(&input.mode) {
        return Err("Invalid payment mode".into());
    }
    if !input.amt.is_finite() || !input.pend.is_finite() || input.amt < 0.0 || input.pend < 0.0 {
        return Err("Invalid amount".into());
    }
    let d = input.date.as_bytes();
    if d.len() != 10 || d[4] != b'-' || d[7] != b'-' {
        return Err("Pick a valid date".into());
    }
    let today = db::today_local(&dbtx).map_err(e)?;
    if input.date.as_str() > today.as_str() {
        return Err("Date cannot be in the future".into());
    }
    if input
        .items
        .iter()
        .any(|i| !i.qty.is_finite() || !i.rate.is_finite() || !(i.qty > 0.0) || i.rate < 0.0)
    {
        return Err("Every item needs a quantity".into());
    }
    if input.amt + input.pend <= 0.0 {
        return Err("Enter an amount greater than 0".into());
    }
    if let Some(eid) = input.id {
        let exists: bool = dbtx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM transactions WHERE id = ?1)",
                params![eid],
                |r| r.get(0),
            )
            .map_err(e)?;
        if !exists {
            return Err("Transaction not found".into());
        }
    }

    // ---------- resolve the party
    let name = input.name.trim().to_string();
    let mobile = input.mobile.trim().to_string();
    let pid: String = match input.party_id.as_deref() {
        Some("cwalk") => {
            if input.kind != "got" {
                return Err("Enter the customer name for a credit entry".into());
            }
            "cwalk".to_string()
        }
        Some(id)
            if !id.is_empty()
                && super::parties::get_party_row(&dbtx, id)
                    .map_err(e)?
                    .is_some() =>
        {
            id.to_string()
        }
        _ => {
            if name.is_empty() {
                if input.kind != "got" {
                    return Err("Enter the customer name for a credit entry".into());
                }
                "cwalk".to_string()
            } else {
                let kind = match input.new_party_kind.as_deref() {
                    Some("s") => "s",
                    _ => "c",
                };
                let new_id = super::parties::next_party_id(&dbtx, kind);
                dbtx.execute(
                    "INSERT INTO parties (id, type, name, company, mobile, email, product, gst, addr, notes, credit_limit, created)
                     VALUES (?1, ?2, ?3, '', ?4, '', '', '', '', '', 0, ?5)",
                    params![new_id, kind, name, mobile, today],
                )
                .map_err(e)?;
                new_id
            }
        }
    };

    // ---------- side effects on the party (mobile if empty, company when provided)
    if pid != "cwalk" {
        let party = super::parties::get_party_row(&dbtx, &pid)
            .map_err(e)?
            .ok_or_else(|| "Party not found".to_string())?;
        if !mobile.is_empty() && party.mobile.trim().is_empty() {
            dbtx.execute(
                "UPDATE parties SET mobile = ?1 WHERE id = ?2",
                params![mobile, pid],
            )
            .map_err(e)?;
        }
        if let Some(co) = &input.company {
            dbtx.execute(
                "UPDATE parties SET company = ?1 WHERE id = ?2",
                params![co.trim(), pid],
            )
            .map_err(e)?;
        }
    }

    // ---------- insert / update
    let sale_int: Option<i64> = input.sale.map(|b| if b { 1 } else { 0 });
    let bill = input.bill.trim();
    let note = input.note.trim();
    let tx_id: i64;

    if let Some(eid) = input.id {
        dbtx.execute(
            "UPDATE transactions
             SET party_id = ?1, kind = ?2, amt = ?3, pend = ?4, sale = ?5, date = ?6, time = ?7,
                 mode = ?8, bill = ?9, note = ?10, updated_at = datetime('now')
             WHERE id = ?11",
            params![
                pid, input.kind, input.amt, input.pend, sale_int, input.date, input.time,
                input.mode, bill, note, eid
            ],
        )
        .map_err(e)?;
        dbtx.execute("DELETE FROM transaction_items WHERE tx_id = ?1", params![eid])
            .map_err(e)?;
        tx_id = eid;
    } else {
        dbtx.execute(
            "INSERT INTO transactions (party_id, kind, amt, pend, sale, date, time, mode, bill, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                pid, input.kind, input.amt, input.pend, sale_int, input.date, input.time,
                input.mode, bill, note
            ],
        )
        .map_err(e)?;
        tx_id = dbtx.last_insert_rowid();

        // Notification for a new customer receipt (mirrors pushN in the original txform).
        if input.kind == "got" && pid.starts_with('c') && input.amt > 0.0 {
            let pname = if pid == "cwalk" {
                "Walk-in customer".to_string()
            } else {
                super::parties::get_party_row(&dbtx, &pid)
                    .map_err(e)?
                    .map(|p| p.name)
                    .unwrap_or_default()
            };
            let cur = super::settings::load_settings(&dbtx).map_err(e)?.cur;
            let msg = format!("{} paid {}", pname, format::inr(input.amt, &cur));
            super::notifications::insert_notification(&dbtx, "Payment received", &msg, "cr")
                .map_err(e)?;
        }
    }

    for (i, item) in input.items.iter().enumerate() {
        dbtx.execute(
            "INSERT INTO transaction_items (tx_id, line_no, code, name, rate, qty)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                tx_id,
                i as i64,
                item.code.trim(),
                item.name.trim(),
                item.rate,
                item.qty
            ],
        )
        .map_err(e)?;
    }

    let saved = load_transaction(&dbtx, tx_id)
        .map_err(e)?
        .ok_or_else(|| "Transaction not found".to_string())?;
    dbtx.commit().map_err(e)?;
    Ok(saved)
}

/// Soft-deletes a transaction into Deleted Records.
#[tauri::command]
pub fn delete_transaction(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;

    let t = load_transaction(&dbtx, id)
        .map_err(e)?
        .ok_or_else(|| "Transaction not found".to_string())?;
    let pname = if t.pid == "cwalk" {
        "Walk-in customer".to_string()
    } else {
        super::parties::get_party_row(&dbtx, &t.pid)
            .map_err(e)?
            .map(|p| p.name)
            .unwrap_or_else(|| "—".to_string())
    };
    let cur = super::settings::load_settings(&dbtx).map_err(e)?.cur;
    // Mirrors JS txInfo(x).
    let info = format!(
        "{}{}{} · {} · {}",
        if t.kind == "got" { "You got " } else { "You gave " },
        format::inr(t.amt, &cur),
        if t.pend > 0.0 {
            format!(" (pending {})", format::inr(t.pend, &cur))
        } else {
            String::new()
        },
        t.note,
        format::when_text(&t.date, &t.time)
    );
    let data_json = serde_json::to_string(&t).map_err(e)?;

    dbtx.execute(
        "INSERT INTO trash (type, name, info, data_json, tx_json) VALUES ('Transaction', ?1, ?2, ?3, NULL)",
        params![pname, info, data_json],
    )
    .map_err(e)?;
    dbtx.execute("DELETE FROM transactions WHERE id = ?1", params![id])
        .map_err(e)?;
    dbtx.commit().map_err(e)?;
    Ok(())
}
