pub mod bootstrap;
pub mod expenses;
pub mod inventory;
pub mod notifications;
pub mod parties;
pub mod reminders;
pub mod settings;
pub mod staff;
pub mod system;
pub mod transactions;
pub mod trash;

use crate::Db;
use rusqlite::Connection;
use std::sync::MutexGuard;

/// Locks the shared SQLite connection.
pub fn lock(db: &Db) -> Result<MutexGuard<'_, Connection>, String> {
    db.0.lock()
        .map_err(|_| "Database is busy, please try again".to_string())
}

/// Shorthand for mapping any displayable error to the String returned by commands.
pub fn e(err: impl std::fmt::Display) -> String {
    err.to_string()
}

pub fn is_valid_mobile(m: &str) -> bool {
    let len = m.chars().count();
    (8..=15).contains(&len) && m.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '+')
}

pub fn digits_only(m: &str) -> String {
    m.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn is_valid_gst(g: &str) -> bool {
    g.chars().count() == 15 && g.chars().all(|c| c.is_ascii_alphanumeric())
}

pub const MODES: [&str; 4] = ["Cash", "UPI", "Bank", "Cheque"];

pub fn valid_mode(m: &str) -> bool {
    MODES.contains(&m)
}

/// True for 'YYYY-MM-DD'.
pub fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}
