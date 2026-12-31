use super::{e, is_iso_date, lock, valid_mode};
use crate::format;
use crate::models::{Expense, ExpenseInput};
use crate::Db;
use rusqlite::{params, Connection, OptionalExtension};

const EXP_COLS: &str = "id, title, amt, cat, date, mode";

fn map_expense(row: &rusqlite::Row<'_>) -> rusqlite::Result<Expense> {
    Ok(Expense {
        id: row.get(0)?,
        title: row.get(1)?,
        amt: row.get(2)?,
        cat: row.get(3)?,
        date: row.get(4)?,
        mode: row.get(5)?,
    })
}

pub(crate) fn load_expenses(conn: &Connection) -> rusqlite::Result<Vec<Expense>> {
    let mut stmt = conn.prepare(&format!("SELECT {EXP_COLS} FROM expenses ORDER BY id ASC"))?;
    let rows = stmt.query_map([], map_expense)?;
    rows.collect()
}

fn get_expense(conn: &Connection, id: i64) -> rusqlite::Result<Option<Expense>> {
    conn.query_row(
        &format!("SELECT {EXP_COLS} FROM expenses WHERE id = ?1"),
        params![id],
        map_expense,
    )
    .optional()
}

fn validate(input: &ExpenseInput) -> Result<(), String> {
    if input.title.trim().is_empty() {
        return Err("Title is required".into());
    }
    if !input.amt.is_finite() || input.amt <= 0.0 {
        return Err("Enter an amount greater than 0".into());
    }
    if !is_iso_date(&input.date) {
        return Err("Pick a valid date".into());
    }
    if !valid_mode(&input.mode) {
        return Err("Invalid payment mode".into());
    }
    Ok(())
}

#[tauri::command]
pub fn list_expenses(db: tauri::State<'_, Db>) -> Result<Vec<Expense>, String> {
    let conn = lock(&db)?;
    load_expenses(&conn).map_err(e)
}

#[tauri::command]
pub fn create_expense(db: tauri::State<'_, Db>, input: ExpenseInput) -> Result<Expense, String> {
    validate(&input)?;
    let cat = match input.cat.trim() {
        "" => "Other",
        c => c,
    };
    let conn = lock(&db)?;
    conn.execute(
        "INSERT INTO expenses (title, amt, cat, date, mode) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![input.title.trim(), input.amt, cat, input.date, input.mode],
    )
    .map_err(e)?;
    let id = conn.last_insert_rowid();
    get_expense(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Expense not found".into())
}

#[tauri::command]
pub fn update_expense(
    db: tauri::State<'_, Db>,
    id: i64,
    input: ExpenseInput,
) -> Result<Expense, String> {
    validate(&input)?;
    let cat = match input.cat.trim() {
        "" => "Other",
        c => c,
    };
    let conn = lock(&db)?;
    let n = conn
        .execute(
            "UPDATE expenses SET title = ?1, amt = ?2, cat = ?3, date = ?4, mode = ?5 WHERE id = ?6",
            params![input.title.trim(), input.amt, cat, input.date, input.mode, id],
        )
        .map_err(e)?;
    if n == 0 {
        return Err("Expense not found".into());
    }
    get_expense(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Expense not found".into())
}

/// Soft-deletes an expense into Deleted Records.
#[tauri::command]
pub fn delete_expense(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;
    let x = get_expense(&dbtx, id)
        .map_err(e)?
        .ok_or_else(|| "Expense not found".to_string())?;
    let cur = super::settings::load_settings(&dbtx).map_err(e)?.cur;
    // Mirrors JS: inr(amt) + ' · ' + cat + ' · ' + fd(date)
    let info = format!(
        "{} · {} · {}",
        format::inr(x.amt, &cur),
        x.cat,
        format::fmt_date(&x.date)
    );
    let data_json = serde_json::to_string(&x).map_err(e)?;
    dbtx.execute(
        "INSERT INTO trash (type, name, info, data_json, tx_json) VALUES ('Expense', ?1, ?2, ?3, NULL)",
        params![x.title, info, data_json],
    )
    .map_err(e)?;
    dbtx.execute("DELETE FROM expenses WHERE id = ?1", params![id])
        .map_err(e)?;
    dbtx.commit().map_err(e)?;
    Ok(())
}
