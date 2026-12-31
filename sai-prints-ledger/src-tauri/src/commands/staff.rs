use super::{e, lock};
use crate::models::{Staff, StaffInput};
use crate::Db;
use rusqlite::{params, Connection, OptionalExtension};

const STAFF_COLS: &str = "id, name, role, sal, present, adv";

fn map_staff(row: &rusqlite::Row<'_>) -> rusqlite::Result<Staff> {
    Ok(Staff {
        id: row.get(0)?,
        name: row.get(1)?,
        role: row.get(2)?,
        sal: row.get(3)?,
        present: row.get::<_, i64>(4)? != 0,
        adv: row.get(5)?,
    })
}

pub(crate) fn load_staff(conn: &Connection) -> rusqlite::Result<Vec<Staff>> {
    let mut stmt = conn.prepare(&format!("SELECT {STAFF_COLS} FROM staff ORDER BY id ASC"))?;
    let rows = stmt.query_map([], map_staff)?;
    rows.collect()
}

fn get_staff(conn: &Connection, id: i64) -> rusqlite::Result<Option<Staff>> {
    conn.query_row(
        &format!("SELECT {STAFF_COLS} FROM staff WHERE id = ?1"),
        params![id],
        map_staff,
    )
    .optional()
}

fn validate(input: &StaffInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("Name is required".into());
    }
    if !input.sal.is_finite() || input.sal < 0.0 {
        return Err("Cannot be negative".into());
    }
    if let Some(a) = input.adv {
        if !a.is_finite() || a < 0.0 {
            return Err("Advance cannot be negative".into());
        }
    }
    Ok(())
}

#[tauri::command]
pub fn list_staff(db: tauri::State<'_, Db>) -> Result<Vec<Staff>, String> {
    let conn = lock(&db)?;
    load_staff(&conn).map_err(e)
}

#[tauri::command]
pub fn create_staff(db: tauri::State<'_, Db>, input: StaffInput) -> Result<Staff, String> {
    validate(&input)?;
    let role = match input.role.trim() {
        "" => "Staff",
        r => r,
    };
    let adv = input.adv.unwrap_or(0.0);
    let conn = lock(&db)?;
    conn.execute(
        "INSERT INTO staff (name, role, sal, adv, present) VALUES (?1, ?2, ?3, ?4, 1)",
        params![input.name.trim(), role, input.sal, adv],
    )
    .map_err(e)?;
    let id = conn.last_insert_rowid();
    get_staff(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Staff member not found".into())
}

#[tauri::command]
pub fn update_staff(
    db: tauri::State<'_, Db>,
    id: i64,
    input: StaffInput,
) -> Result<Staff, String> {
    validate(&input)?;
    let role = match input.role.trim() {
        "" => "Staff",
        r => r,
    };
    let conn = lock(&db)?;
    let existing = get_staff(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Staff member not found".to_string())?;
    let adv = input.adv.unwrap_or(existing.adv);
    conn.execute(
        "UPDATE staff SET name = ?1, role = ?2, sal = ?3, adv = ?4 WHERE id = ?5",
        params![input.name.trim(), role, input.sal, adv, id],
    )
    .map_err(e)?;
    get_staff(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Staff member not found".into())
}

/// Flips the "Present today" flag of a staff member.
#[tauri::command]
pub fn toggle_attendance(db: tauri::State<'_, Db>, id: i64) -> Result<Staff, String> {
    let conn = lock(&db)?;
    let n = conn
        .execute("UPDATE staff SET present = 1 - present WHERE id = ?1", params![id])
        .map_err(e)?;
    if n == 0 {
        return Err("Staff member not found".into());
    }
    get_staff(&conn, id)
        .map_err(e)?
        .ok_or_else(|| "Staff member not found".into())
}

#[tauri::command]
pub fn delete_staff(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let conn = lock(&db)?;
    conn.execute("DELETE FROM staff WHERE id = ?1", params![id])
        .map_err(e)?;
    Ok(())
}
