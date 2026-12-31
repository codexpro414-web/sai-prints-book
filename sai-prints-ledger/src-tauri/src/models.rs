// Serde models. Output field names match the objects used by the original frontend
// (limit, pid, min, t/m/c/h, tid, at, openCash ...) so app.js stays nearly untouched.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_cur() -> String {
    "INR".to_string()
}

fn default_kind() -> String {
    "c".to_string()
}

// ---------------------------------------------------------------- settings

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    #[serde(rename = "openCash")]
    pub open_cash: f64,
    pub remind: bool,
    pub wa: bool,
    pub biz: String,
    pub owner: String,
    pub phone: String,
    pub gst: String,
    pub addr: String,
    pub cur: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    pub biz: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub gst: String,
    #[serde(default)]
    pub addr: String,
    #[serde(default = "default_cur")]
    pub cur: String,
    #[serde(default)]
    pub open_cash: f64,
}

// ---------------------------------------------------------------- parties

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Party {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub mobile: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub product: String,
    #[serde(default)]
    pub gst: String,
    #[serde(default)]
    pub addr: String,
    #[serde(default)]
    pub notes: String,
    pub limit: f64,
    #[serde(default)]
    pub created: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PartyInput {
    #[serde(default = "default_kind")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub mobile: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub product: String,
    #[serde(default)]
    pub gst: String,
    #[serde(default)]
    pub limit: f64,
    #[serde(default)]
    pub addr: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub opening_balance: f64,
    #[serde(default)]
    pub balance_type: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct ImportRow {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mobile: String,
}

// ---------------------------------------------------------------- transactions

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TxItem {
    pub code: String,
    pub name: String,
    pub rate: f64,
    pub qty: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Transaction {
    pub id: i64,
    pub pid: String,
    pub kind: String,
    pub amt: f64,
    pub pend: f64,
    #[serde(default)]
    pub sale: Option<bool>,
    pub date: String,
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub items: Vec<TxItem>,
    pub mode: String,
    #[serde(default)]
    pub bill: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TxInput {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub party_id: Option<String>,
    #[serde(default)]
    pub new_party_kind: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mobile: String,
    #[serde(default)]
    pub company: Option<String>,
    pub kind: String,
    pub amt: f64,
    #[serde(default)]
    pub pend: f64,
    #[serde(default)]
    pub sale: Option<bool>,
    pub date: String,
    #[serde(default)]
    pub time: String,
    pub mode: String,
    #[serde(default)]
    pub bill: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub items: Vec<TxItem>,
}

// ---------------------------------------------------------------- inventory

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InventoryItem {
    pub id: i64,
    pub name: String,
    pub stock: f64,
    pub price: f64,
    #[serde(rename = "min")]
    pub min_stock: f64,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ItemInput {
    pub name: String,
    #[serde(default)]
    pub stock: f64,
    #[serde(default)]
    pub price: f64,
    #[serde(default)]
    pub min_stock: f64,
}

// ---------------------------------------------------------------- expenses

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Expense {
    pub id: i64,
    pub title: String,
    pub amt: f64,
    pub cat: String,
    pub date: String,
    pub mode: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseInput {
    pub title: String,
    pub amt: f64,
    pub cat: String,
    pub date: String,
    pub mode: String,
}

// ---------------------------------------------------------------- staff

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Staff {
    pub id: i64,
    pub name: String,
    pub role: String,
    pub sal: f64,
    pub present: bool,
    pub adv: f64,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StaffInput {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub sal: f64,
    #[serde(default)]
    pub adv: Option<f64>,
}

// ---------------------------------------------------------------- notifications

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Notification {
    pub id: i64,
    #[serde(rename = "t")]
    pub title: String,
    #[serde(rename = "m")]
    pub message: String,
    #[serde(rename = "c")]
    pub color: String,
    #[serde(rename = "h")]
    pub hours_ago: i64,
    pub read: bool,
}

// ---------------------------------------------------------------- trash

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TrashEntry {
    #[serde(rename = "tid")]
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub info: String,
    pub data: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx: Option<Vec<Transaction>>,
    pub at: String,
    /// Set when the record was cleared from Deleted Records (kept for CSV history).
    #[serde(
        rename = "clearedAt",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub cleared_at: Option<String>,
}

// ---------------------------------------------------------------- rates

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RateItem {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub rate: f64,
}

// ---------------------------------------------------------------- bootstrap

#[derive(Serialize)]
pub struct Bootstrap {
    pub cust: Vec<Party>,
    pub supp: Vec<Party>,
    pub tx: Vec<Transaction>,
    pub items: Vec<InventoryItem>,
    pub exp: Vec<Expense>,
    pub staff: Vec<Staff>,
    pub notif: Vec<Notification>,
    pub trash: Vec<TrashEntry>,
    pub settings: Settings,
    pub rem: BTreeMap<String, String>,
    /// [code, name, rate] triples - the same shape as the original JS `RATES` array.
    pub rates: Vec<(String, String, f64)>,
}
