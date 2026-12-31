use super::transactions::{due, load_transactions_for_party};
use super::{digits_only, e, is_valid_gst, is_valid_mobile, lock};
use crate::db;
use crate::format;
use crate::models::{ImportRow, Party, PartyInput};
use crate::Db;
use rusqlite::{params, Connection, OptionalExtension};

fn map_party(row: &rusqlite::Row<'_>) -> rusqlite::Result<Party> {
    Ok(Party {
        id: row.get(0)?,
        name: row.get(1)?,
        company: row.get(2)?,
        mobile: row.get(3)?,
        email: row.get(4)?,
        product: row.get(5)?,
        gst: row.get(6)?,
        addr: row.get(7)?,
        notes: row.get(8)?,
        limit: row.get(9)?,
        created: row.get(10)?,
    })
}

const PARTY_COLS: &str =
    "id, name, company, mobile, email, product, gst, addr, notes, credit_limit, created";

pub(crate) fn load_parties(conn: &Connection, kind: &str) -> rusqlite::Result<Vec<Party>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {PARTY_COLS} FROM parties WHERE type = ?1 ORDER BY rowid DESC"
    ))?;
    let rows = stmt.query_map(params![kind], map_party)?;
    rows.collect()
}

pub(crate) fn get_party_row(conn: &Connection, id: &str) -> rusqlite::Result<Option<Party>> {
    conn.query_row(
        &format!("SELECT {PARTY_COLS} FROM parties WHERE id = ?1"),
        params![id],
        map_party,
    )
    .optional()
}

/// Generates the next unique party id ('c<epoch_ms>' / 's<epoch_ms>').
pub(crate) fn next_party_id(conn: &Connection, kind: &str) -> String {
    let mut n = db::now_millis();
    loop {
        let id = format!("{}{}", kind, n);
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM parties WHERE id = ?1)",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !exists {
            return id;
        }
        n += 1;
    }
}

fn valid_email(m: &str) -> bool {
    // mirrors /^\S+@\S+\.\S+$/ (no whitespace, single @, dotted domain)
    let mut parts = m.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(a), Some(b), None) => {
            !a.is_empty()
                && !a.chars().any(|c| c.is_whitespace())
                && !b.chars().any(|c| c.is_whitespace())
                && b.contains('.')
                && b.split('.').all(|p| !p.is_empty())
        }
        _ => false,
    }
}

fn validate(
    conn: &Connection,
    input: &PartyInput,
    kind: &str,
    exclude_id: Option<&str>,
) -> Result<(), String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("Name is required".into());
    }
    let mob = input.mobile.trim();
    if (kind == "s" && mob.is_empty()) || (!mob.is_empty() && !is_valid_mobile(mob)) {
        return Err("Enter a valid mobile number".into());
    }
    let dig = digits_only(mob);
    if !dig.is_empty() {
        let mut stmt = conn.prepare("SELECT id, mobile FROM parties").map_err(e)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(e)?;
        for row in rows {
            let (id, m) = row.map_err(e)?;
            if Some(id.as_str()) != exclude_id && digits_only(&m) == dig {
                return Err("This mobile number already exists".into());
            }
        }
    }
    if kind == "c" && !input.email.trim().is_empty() && !valid_email(input.email.trim()) {
        return Err("Enter a valid email".into());
    }
    if !input.gst.trim().is_empty() && !is_valid_gst(input.gst.trim()) {
        return Err("GSTIN must be 15 letters/digits".into());
    }
    if !input.limit.is_finite() || input.limit < 0.0 {
        return Err("Credit limit cannot be negative".into());
    }
    if !input.opening_balance.is_finite() || input.opening_balance < 0.0 {
        return Err("Opening balance cannot be negative".into());
    }
    Ok(())
}

#[tauri::command]
pub fn list_parties(db: tauri::State<'_, Db>, kind: Option<String>) -> Result<Vec<Party>, String> {
    let conn = lock(&db)?;
    match kind.as_deref() {
        Some("c") => load_parties(&conn, "c").map_err(e),
        Some("s") => load_parties(&conn, "s").map_err(e),
        _ => {
            let mut all = load_parties(&conn, "c").map_err(e)?;
            all.extend(load_parties(&conn, "s").map_err(e)?);
            Ok(all)
        }
    }
}

#[tauri::command]
pub fn get_party(db: tauri::State<'_, Db>, id: String) -> Result<Party, String> {
    let conn = lock(&db)?;
    get_party_row(&conn, &id)
        .map_err(e)?
        .ok_or_else(|| "Party not found".to_string())
}

#[tauri::command]
pub fn create_party(db: tauri::State<'_, Db>, input: PartyInput) -> Result<Party, String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;

    let kind = if input.kind == "s" { "s" } else { "c" };
    validate(&dbtx, &input, kind, None)?;

    let id = next_party_id(&dbtx, kind);
    let today = db::today_local(&dbtx).map_err(e)?;
    let gst = input.gst.trim().to_uppercase();
    let email = if kind == "c" {
        input.email.trim().to_string()
    } else {
        String::new()
    };
    let product = if kind == "s" {
        input.product.trim().to_string()
    } else {
        String::new()
    };

    dbtx.execute(
        "INSERT INTO parties (id, type, name, company, mobile, email, product, gst, addr, notes, credit_limit, created)
         VALUES (?1, ?2, ?3, '', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id,
            kind,
            input.name.trim(),
            input.mobile.trim(),
            email,
            product,
            gst,
            input.addr.trim(),
            input.notes.trim(),
            input.limit,
            today
        ],
    )
    .map_err(e)?;

    // Opening balance -> "Opening balance" transaction (same mapping as the original UI).
    if input.opening_balance > 0.0 {
        let gets = matches!(
            input.balance_type.as_deref(),
            Some("get") | Some("You will get")
        );
        let is_customer = kind == "c";
        let tx_kind = if is_customer == gets { "gave" } else { "got" };
        let time = db::now_time_local(&dbtx).map_err(e)?;
        dbtx.execute(
            "INSERT INTO transactions (party_id, kind, amt, pend, sale, date, time, mode, bill, note)
             VALUES (?1, ?2, ?3, 0, NULL, ?4, ?5, 'Cash', '', 'Opening balance')",
            params![id, tx_kind, input.opening_balance, today, time],
        )
        .map_err(e)?;
    }

    let party = get_party_row(&dbtx, &id)
        .map_err(e)?
        .ok_or_else(|| "Could not create party".to_string())?;
    dbtx.commit().map_err(e)?;
    Ok(party)
}

#[tauri::command]
pub fn update_party(
    db: tauri::State<'_, Db>,
    id: String,
    input: PartyInput,
) -> Result<Party, String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;

    let existing = get_party_row(&dbtx, &id)
        .map_err(e)?
        .ok_or_else(|| "Party not found".to_string())?;
    let kind = if existing.id.starts_with('s') { "s" } else { "c" };
    validate(&dbtx, &input, kind, Some(&id))?;

    let gst = input.gst.trim().to_uppercase();
    let email = if kind == "c" {
        input.email.trim().to_string()
    } else {
        existing.email.clone()
    };
    let product = if kind == "s" {
        input.product.trim().to_string()
    } else {
        existing.product.clone()
    };

    dbtx.execute(
        "UPDATE parties SET name = ?1, mobile = ?2, email = ?3, product = ?4, gst = ?5,
                            addr = ?6, notes = ?7, credit_limit = ?8
         WHERE id = ?9",
        params![
            input.name.trim(),
            input.mobile.trim(),
            email,
            product,
            gst,
            input.addr.trim(),
            input.notes.trim(),
            input.limit,
            id
        ],
    )
    .map_err(e)?;

    let party = get_party_row(&dbtx, &id)
        .map_err(e)?
        .ok_or_else(|| "Party not found".to_string())?;
    dbtx.commit().map_err(e)?;
    Ok(party)
}

/// Soft-deletes a party together with its whole ledger (restorable from Deleted Records).
#[tauri::command]
pub fn delete_party(db: tauri::State<'_, Db>, id: String) -> Result<(), String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;

    let party = get_party_row(&dbtx, &id)
        .map_err(e)?
        .ok_or_else(|| "Party not found".to_string())?;
    let txs = load_transactions_for_party(&dbtx, &id).map_err(e)?;
    let is_customer = party.id.starts_with('c');

    // Balance mirroring JS stats(): customers sum due(x); suppliers sum(got) - sum(gave).
    let mut bal = 0.0f64;
    for t in &txs {
        if is_customer {
            bal += due(t);
        } else if t.kind == "got" {
            bal += t.amt;
        } else {
            bal -= t.amt;
        }
    }
    bal = (bal * 100.0).round() / 100.0;

    let settings = super::settings::load_settings(&dbtx).map_err(e)?;
    let info = format!(
        "{}Balance {} · {} transactions",
        if party.mobile.is_empty() {
            String::new()
        } else {
            format!("{} · ", party.mobile)
        },
        format::sgn(bal, &settings.cur),
        txs.len()
    );
    let kind = if is_customer { "Customer" } else { "Supplier" };
    let data_json = serde_json::to_string(&party).map_err(e)?;
    let tx_json = serde_json::to_string(&txs).map_err(e)?;

    dbtx.execute(
        "INSERT INTO trash (type, name, info, data_json, tx_json) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![kind, party.name, info, data_json, tx_json],
    )
    .map_err(e)?;
    dbtx.execute("DELETE FROM transactions WHERE party_id = ?1", params![id])
        .map_err(e)?;
    dbtx.execute("DELETE FROM parties WHERE id = ?1", params![id])
        .map_err(e)?;
    dbtx.commit().map_err(e)?;
    Ok(())
}

/// Bulk insert from the CSV importer (name + mobile only, no validation - same as the original UI).
#[tauri::command]
pub fn import_parties(
    db: tauri::State<'_, Db>,
    kind: String,
    rows: Vec<ImportRow>,
) -> Result<u32, String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;
    let k = if kind == "s" { "s" } else { "c" };
    let today = db::today_local(&dbtx).map_err(e)?;
    let mut count: u32 = 0;
    let mut offset: i64 = 0;

    for row in rows {
        let name = row.name.trim();
        let mobile = row.mobile.trim();
        if name.is_empty() {
            continue;
        }
        let mut n = db::now_millis() + offset;
        offset += 1;
        let id = loop {
            let cand = format!("{}{}", k, n);
            let exists: bool = dbtx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM parties WHERE id = ?1)",
                    params![cand],
                    |r| r.get(0),
                )
                .map_err(e)?;
            if !exists {
                break cand;
            }
            n += 1;
        };
        dbtx.execute(
            "INSERT INTO parties (id, type, name, company, mobile, email, product, gst, addr, notes, credit_limit, created)
             VALUES (?1, ?2, ?3, '', ?4, '', '', '', '', '', 0, ?5)",
            params![id, k, name, mobile, today],
        )
        .map_err(e)?;
        count += 1;
    }

    dbtx.commit().map_err(e)?;
    Ok(count)
}
