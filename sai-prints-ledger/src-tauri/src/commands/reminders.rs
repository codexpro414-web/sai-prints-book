use super::{e, is_iso_date, lock};
use crate::Db;
use rusqlite::params;

/// Marks a customer as reminded on `date` ('YYYY-MM-DD').
#[tauri::command]
pub fn set_reminder(db: tauri::State<'_, Db>, party_id: String, date: String) -> Result<(), String> {
    if !is_iso_date(&date) {
        return Err("Invalid date".into());
    }
    let conn = lock(&db)?;
    conn.execute(
        "INSERT INTO reminders (party_id, reminded_on) VALUES (?1, ?2)
         ON CONFLICT(party_id) DO UPDATE SET reminded_on = excluded.reminded_on",
        params![party_id, date],
    )
    .map_err(e)?;
    Ok(())
}

/// Marks several customers as reminded on the same date (used by "Remind all overdue").
#[tauri::command]
pub fn set_reminders(
    db: tauri::State<'_, Db>,
    ids: Vec<String>,
    date: String,
) -> Result<u32, String> {
    if !is_iso_date(&date) {
        return Err("Invalid date".into());
    }
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;
    {
        let mut stmt = dbtx
            .prepare(
                "INSERT INTO reminders (party_id, reminded_on) VALUES (?1, ?2)
                 ON CONFLICT(party_id) DO UPDATE SET reminded_on = excluded.reminded_on",
            )
            .map_err(e)?;
        for id in &ids {
            stmt.execute(params![id, date]).map_err(e)?;
        }
    }
    dbtx.commit().map_err(e)?;
    Ok(ids.len() as u32)
}

#[tauri::command]
pub fn clear_reminder(db: tauri::State<'_, Db>, party_id: String) -> Result<(), String> {
    let conn = lock(&db)?;
    conn.execute("DELETE FROM reminders WHERE party_id = ?1", params![party_id])
        .map_err(e)?;
    Ok(())
}
