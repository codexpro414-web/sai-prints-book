use super::{e, is_valid_gst, is_valid_mobile, lock};
use crate::models::{RateItem, Settings, SettingsInput};
use crate::Db;
use rusqlite::{params, Connection};
use std::collections::BTreeMap;

pub(crate) fn load_settings(conn: &Connection) -> rusqlite::Result<Settings> {
    conn.query_row(
        "SELECT open_cash, remind, wa, biz, owner, phone, gst, addr, cur FROM settings WHERE id = 1",
        [],
        |r| {
            Ok(Settings {
                open_cash: r.get(0)?,
                remind: r.get::<_, i64>(1)? != 0,
                wa: r.get::<_, i64>(2)? != 0,
                biz: r.get(3)?,
                owner: r.get(4)?,
                phone: r.get(5)?,
                gst: r.get(6)?,
                addr: r.get(7)?,
                cur: r.get(8)?,
            })
        },
    )
}

pub(crate) fn load_reminders(conn: &Connection) -> rusqlite::Result<BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT party_id, reminded_on FROM reminders")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (k, v) = row?;
        map.insert(k, v);
    }
    Ok(map)
}

#[tauri::command]
pub fn get_settings(db: tauri::State<'_, Db>) -> Result<Settings, String> {
    let conn = lock(&db)?;
    load_settings(&conn).map_err(e)
}

#[tauri::command]
pub fn save_settings(db: tauri::State<'_, Db>, input: SettingsInput) -> Result<Settings, String> {
    let conn = lock(&db)?;
    let biz = input.biz.trim();
    if biz.is_empty() {
        return Err("Business name is required".into());
    }
    let phone = input.phone.trim();
    if !phone.is_empty() && !is_valid_mobile(phone) {
        return Err("Enter a valid phone number".into());
    }
    let gst = input.gst.trim();
    if !gst.is_empty() && !is_valid_gst(gst) {
        return Err("GSTIN must be 15 letters/digits".into());
    }
    if !["INR", "USD", "AED"].contains(&input.cur.as_str()) {
        return Err("Invalid currency".into());
    }
    if !input.open_cash.is_finite() || input.open_cash < 0.0 {
        return Err("Opening cash cannot be negative".into());
    }
    conn.execute(
        "UPDATE settings
         SET biz = ?1, owner = ?2, phone = ?3, gst = ?4, addr = ?5, cur = ?6, open_cash = ?7,
             updated_at = datetime('now')
         WHERE id = 1",
        params![
            biz,
            input.owner.trim(),
            phone,
            gst.to_uppercase(),
            input.addr.trim(),
            input.cur,
            input.open_cash
        ],
    )
    .map_err(e)?;
    load_settings(&conn).map_err(e)
}

/// Flips a boolean preference (`remind` or `wa`) and returns the updated settings.
#[tauri::command]
pub fn toggle_setting(db: tauri::State<'_, Db>, key: String) -> Result<Settings, String> {
    let conn = lock(&db)?;
    let column = match key.as_str() {
        "remind" => "remind",
        "wa" => "wa",
        _ => return Err("Unknown setting".into()),
    };
    conn.execute(
        &format!("UPDATE settings SET {column} = 1 - {column}, updated_at = datetime('now') WHERE id = 1"),
        [],
    )
    .map_err(e)?;
    load_settings(&conn).map_err(e)
}

/// The 91 printing rates seeded from the original RATES table.
#[tauri::command]
pub fn list_rates(db: tauri::State<'_, Db>) -> Result<Vec<RateItem>, String> {
    let conn = lock(&db)?;
    let mut stmt = conn
        .prepare("SELECT id, code, name, rate FROM rate_items ORDER BY id ASC")
        .map_err(e)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(RateItem {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                rate: r.get(3)?,
            })
        })
        .map_err(e)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(e)
}
