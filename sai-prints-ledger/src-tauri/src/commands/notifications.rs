use super::{e, lock};
use crate::models::Notification;
use crate::Db;
use rusqlite::{params, Connection};

pub(crate) fn insert_notification(
    conn: &Connection,
    title: &str,
    message: &str,
    color: &str,
) -> rusqlite::Result<()> {
    let c = match color {
        "cr" | "db" | "pri" => color,
        _ => "pri",
    };
    conn.execute(
        "INSERT INTO notifications (title, message, color, hours_ago, is_read) VALUES (?1, ?2, ?3, 0, 0)",
        params![title, message, c],
    )?;
    Ok(())
}

pub(crate) fn load_notifications(conn: &Connection) -> rusqlite::Result<Vec<Notification>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, message, color, hours_ago, is_read FROM notifications ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Notification {
            id: r.get(0)?,
            title: r.get(1)?,
            message: r.get(2)?,
            color: r.get(3)?,
            hours_ago: r.get(4)?,
            read: r.get::<_, i64>(5)? != 0,
        })
    })?;
    rows.collect()
}

#[tauri::command]
pub fn list_notifications(db: tauri::State<'_, Db>) -> Result<Vec<Notification>, String> {
    let conn = lock(&db)?;
    load_notifications(&conn).map_err(e)
}

#[tauri::command]
pub fn add_notification(
    db: tauri::State<'_, Db>,
    title: String,
    message: String,
    color: String,
) -> Result<Notification, String> {
    let conn = lock(&db)?;
    let c = match color.as_str() {
        "cr" | "db" | "pri" => color.as_str(),
        _ => "pri",
    };
    conn.execute(
        "INSERT INTO notifications (title, message, color, hours_ago, is_read) VALUES (?1, ?2, ?3, 0, 0)",
        params![title, message, c],
    )
    .map_err(e)?;
    let id = conn.last_insert_rowid();
    conn.query_row(
        "SELECT id, title, message, color, hours_ago, is_read FROM notifications WHERE id = ?1",
        params![id],
        |r| {
            Ok(Notification {
                id: r.get(0)?,
                title: r.get(1)?,
                message: r.get(2)?,
                color: r.get(3)?,
                hours_ago: r.get(4)?,
                read: r.get::<_, i64>(5)? != 0,
            })
        },
    )
    .map_err(e)
}

#[tauri::command]
pub fn mark_notification_read(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let conn = lock(&db)?;
    conn.execute("UPDATE notifications SET is_read = 1 WHERE id = ?1", params![id])
        .map_err(e)?;
    Ok(())
}

#[tauri::command]
pub fn mark_all_read(db: tauri::State<'_, Db>) -> Result<u32, String> {
    let conn = lock(&db)?;
    let n = conn
        .execute("UPDATE notifications SET is_read = 1 WHERE is_read = 0", [])
        .map_err(e)?;
    Ok(n as u32)
}

#[tauri::command]
pub fn delete_notification(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let conn = lock(&db)?;
    conn.execute("DELETE FROM notifications WHERE id = ?1", params![id])
        .map_err(e)?;
    Ok(())
}
