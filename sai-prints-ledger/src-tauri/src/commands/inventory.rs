use super::{e, lock};
use crate::format;
use crate::models::{InventoryItem, ItemInput};
use crate::Db;
use rusqlite::{params, Connection, OptionalExtension};

fn map_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<InventoryItem> {
    Ok(InventoryItem {
        id: row.get(0)?,
        name: row.get(1)?,
        stock: row.get(2)?,
        price: row.get(3)?,
        min_stock: row.get(4)?,
    })
}

const ITEM_COLS: &str = "id, name, stock, price, min_stock";

pub(crate) fn load_items(conn: &Connection) -> rusqlite::Result<Vec<InventoryItem>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {ITEM_COLS} FROM inventory_items ORDER BY id ASC"
    ))?;
    let rows = stmt.query_map([], map_item)?;
    rows.collect()
}

pub(crate) fn get_item(conn: &Connection, id: i64) -> rusqlite::Result<Option<InventoryItem>> {
    conn.query_row(
        &format!("SELECT {ITEM_COLS} FROM inventory_items WHERE id = ?1"),
        params![id],
        map_item,
    )
    .optional()
}

fn validate(input: &ItemInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("Item name is required".into());
    }
    if !input.stock.is_finite() || !input.price.is_finite() || !input.min_stock.is_finite() {
        return Err("Invalid number".into());
    }
    if input.stock < 0.0 || input.price < 0.0 || input.min_stock < 0.0 {
        return Err("Values cannot be negative".into());
    }
    Ok(())
}

#[tauri::command]
pub fn list_items(db: tauri::State<'_, Db>) -> Result<Vec<InventoryItem>, String> {
    let conn = lock(&db)?;
    load_items(&conn).map_err(e)
}

#[tauri::command]
pub fn create_item(db: tauri::State<'_, Db>, input: ItemInput) -> Result<InventoryItem, String> {
    validate(&input)?;
    let conn = lock(&db)?;
    conn.execute(
        "INSERT INTO inventory_items (name, stock, price, min_stock) VALUES (?1, ?2, ?3, ?4)",
        params![input.name.trim(), input.stock, input.price, input.min_stock],
    )
    .map_err(e)?;
    let id = conn.last_insert_rowid();
    get_item(&conn, id).map_err(e)?.ok_or_else(|| "Item not found".into())
}

#[tauri::command]
pub fn update_item(
    db: tauri::State<'_, Db>,
    id: i64,
    input: ItemInput,
) -> Result<InventoryItem, String> {
    validate(&input)?;
    let conn = lock(&db)?;
    let n = conn
        .execute(
            "UPDATE inventory_items SET name = ?1, stock = ?2, price = ?3, min_stock = ?4 WHERE id = ?5",
            params![input.name.trim(), input.stock, input.price, input.min_stock, id],
        )
        .map_err(e)?;
    if n == 0 {
        return Err("Item not found".into());
    }
    get_item(&conn, id).map_err(e)?.ok_or_else(|| "Item not found".into())
}

/// Adds `delta` to the stock (clamped at 0). When stock crosses from above `min_stock`
/// to at/below it, mirrors the original UI by recording a "Low stock" notification.
#[tauri::command]
pub fn adjust_stock(
    db: tauri::State<'_, Db>,
    id: i64,
    delta: f64,
) -> Result<InventoryItem, String> {
    if !delta.is_finite() {
        return Err("Invalid quantity".into());
    }
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;
    let item = get_item(&dbtx, id)
        .map_err(e)?
        .ok_or_else(|| "Item not found".to_string())?;
    let was = item.stock;
    let now = (was + delta).max(0.0);
    dbtx.execute(
        "UPDATE inventory_items SET stock = ?1 WHERE id = ?2",
        params![now, id],
    )
    .map_err(e)?;
    if was > item.min_stock && now <= item.min_stock {
        super::notifications::insert_notification(
            &dbtx,
            "Low stock",
            &format!("{} is at or below minimum stock", item.name),
            "db",
        )
        .map_err(e)?;
    }
    let updated = get_item(&dbtx, id)
        .map_err(e)?
        .ok_or_else(|| "Item not found".to_string())?;
    dbtx.commit().map_err(e)?;
    Ok(updated)
}

/// Soft-deletes an inventory item into Deleted Records.
#[tauri::command]
pub fn delete_item(db: tauri::State<'_, Db>, id: i64) -> Result<(), String> {
    let mut conn = lock(&db)?;
    let dbtx = conn.transaction().map_err(e)?;
    let item = get_item(&dbtx, id)
        .map_err(e)?
        .ok_or_else(|| "Item not found".to_string())?;
    let cur = super::settings::load_settings(&dbtx).map_err(e)?.cur;
    let info = format!("Stock {} · {}", format::num(item.stock), format::inr(item.price, &cur));
    let data_json = serde_json::to_string(&item).map_err(e)?;
    dbtx.execute(
        "INSERT INTO trash (type, name, info, data_json, tx_json) VALUES ('Item', ?1, ?2, ?3, NULL)",
        params![item.name, info, data_json],
    )
    .map_err(e)?;
    dbtx.execute("DELETE FROM inventory_items WHERE id = ?1", params![id])
        .map_err(e)?;
    dbtx.commit().map_err(e)?;
    Ok(())
}
