mod commands;
mod db;
mod format;
mod models;
mod rates_seed;

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

/// Shared application state: the single SQLite connection plus the database file path.
pub struct Db(pub Mutex<Connection>, pub PathBuf);

/// Picks the folder that holds `sai-prints.db`:
/// - portable mode: `<folder of the exe>\data` (travels with the app folder, e.g.
///   `data\sai-prints.db` next to the repository-root `Sai Prints.exe`);
/// - fallback: the per-user app data dir (`%APPDATA%\com.saiprints.ledger`), used only
///   when the exe folder is not writable (e.g. installed under Program Files).
fn pick_data_dir(exe_dir: Option<&Path>, fallback: &Path) -> (PathBuf, bool) {
    if let Some(folder) = exe_dir {
        let dir = folder.join("data");
        if std::fs::create_dir_all(&dir).is_ok() && dir_is_writable(&dir) {
            return (dir, true);
        }
    }
    let _ = std::fs::create_dir_all(fallback);
    (fallback.to_path_buf(), false)
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// One-time copy of an existing database from the old `%APPDATA%` location when
/// switching to the portable `data` folder. Never overwrites a portable database.
/// `VACUUM INTO` produces a clean single-file copy including un-checkpointed WAL data.
fn migrate_legacy_db(legacy_dir: &Path, target: &Path) {
    if target.exists() {
        return;
    }
    let legacy = legacy_dir.join("sai-prints.db");
    if !legacy.exists() {
        return;
    }
    let Some(target_str) = target.to_str() else {
        return;
    };
    if let Ok(old) = Connection::open(&legacy) {
        let _ = old.execute("VACUUM INTO ?1", [target_str]);
    }
}

/// Merges the WAL journal into the main database file so `sai-prints.db` stays a
/// complete standalone file after a normal close (safe to copy/back up on its own).
fn checkpoint(conn: &Connection) {
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Portable by default: <exe folder>\data\sai-prints.db (created on first launch).
            // Falls back to %APPDATA%\com.saiprints.ledger\sai-prints.db if the exe folder
            // is read-only.
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf));
            let legacy_dir = app.path().app_data_dir()?;
            let (dir, portable) = pick_data_dir(exe_dir.as_deref(), &legacy_dir);
            let path = dir.join("sai-prints.db");
            if portable {
                migrate_legacy_db(&legacy_dir, &path);
            }
            let conn = db::open(&path).map_err(|err| {
                std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Could not open database at {}: {err}", path.display()),
                )
            })?;
            app.manage(Db(Mutex::new(conn), path));

            // Turn off WebView2 form suggestions and password autosave so the login
            // fields never show recently typed values or saved credentials.
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.with_webview(|webview| unsafe {
                    use webview2_com::Microsoft::Web::WebView2::Win32::{
                        ICoreWebView2Profile6, ICoreWebView2_13,
                    };
                    use windows_core::Interface;
                    if let Ok(core) = webview.controller().CoreWebView2() {
                        if let Ok(core13) = core.cast::<ICoreWebView2_13>() {
                            if let Ok(profile) = core13.Profile() {
                                if let Ok(p6) = profile.cast::<ICoreWebView2Profile6>() {
                                    let _ = p6.SetIsGeneralAutofillEnabled(false);
                                    let _ = p6.SetIsPasswordAutosaveEnabled(false);
                                }
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap::bootstrap,
            commands::bootstrap::reset_all,
            commands::bootstrap::db_path,
            commands::system::write_export,
            commands::system::open_external,
            commands::parties::list_parties,
            commands::parties::get_party,
            commands::parties::create_party,
            commands::parties::update_party,
            commands::parties::delete_party,
            commands::parties::import_parties,
            commands::transactions::list_transactions,
            commands::transactions::get_transaction,
            commands::transactions::save_transaction,
            commands::transactions::delete_transaction,
            commands::inventory::list_items,
            commands::inventory::create_item,
            commands::inventory::update_item,
            commands::inventory::adjust_stock,
            commands::inventory::delete_item,
            commands::expenses::list_expenses,
            commands::expenses::create_expense,
            commands::expenses::update_expense,
            commands::expenses::delete_expense,
            commands::staff::list_staff,
            commands::staff::create_staff,
            commands::staff::update_staff,
            commands::staff::toggle_attendance,
            commands::staff::delete_staff,
            commands::notifications::list_notifications,
            commands::notifications::add_notification,
            commands::notifications::mark_notification_read,
            commands::notifications::mark_all_read,
            commands::notifications::delete_notification,
            commands::reminders::set_reminder,
            commands::reminders::set_reminders,
            commands::reminders::clear_reminder,
            commands::trash::list_trash,
            commands::trash::list_trash_all,
            commands::trash::restore_trash,
            commands::trash::purge_trash,
            commands::trash::clear_trash,
            commands::trash::clear_all_trash,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::toggle_setting,
            commands::settings::list_rates,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Sai Prints");
    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(db) = app_handle.try_state::<Db>() {
                if let Ok(conn) = db.0.lock() {
                    checkpoint(&conn);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "sai-prints-{tag}-{}-{}",
            std::process::id(),
            db::now_millis()
        ))
    }

    #[test]
    fn data_dir_prefers_portable_folder_next_to_exe() {
        let base = temp_base("paths");
        let exe_dir = base.join("app");
        let fallback = base.join("fallback");
        std::fs::create_dir_all(&exe_dir).unwrap();

        let (dir, portable) = pick_data_dir(Some(&exe_dir), &fallback);
        assert!(portable);
        assert_eq!(dir, exe_dir.join("data"));
        assert!(dir.is_dir());

        // No usable exe folder -> per-user app data fallback.
        let (dir, portable) = pick_data_dir(None, &fallback);
        assert!(!portable);
        assert_eq!(dir, fallback);
        assert!(dir.is_dir());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn opening_old_database_adds_cleared_at_and_keeps_deleted_records() {
        let base = temp_base("v2");
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("sai-prints.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE trash (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   type TEXT NOT NULL,
                   name TEXT NOT NULL,
                   info TEXT NOT NULL DEFAULT '',
                   data_json TEXT NOT NULL,
                   tx_json TEXT,
                   deleted_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                 );
                 INSERT INTO trash (type, name, info, data_json) VALUES ('Item', 'Old item', 'info', '{}');",
            )
            .unwrap();
        }

        let conn = db::open(&path).unwrap();
        let all = commands::trash::load_trash_all(&conn).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "Old item");
        assert!(all[0].cleared_at.is_none());
        assert_eq!(commands::trash::load_trash(&conn).unwrap().len(), 1);

        let cleared = conn
            .execute(
                "UPDATE trash SET cleared_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE cleared_at IS NULL",
                [],
            )
            .unwrap();
        assert_eq!(cleared, 1);
        assert!(commands::trash::load_trash(&conn).unwrap().is_empty());
        let all = commands::trash::load_trash_all(&conn).unwrap();
        assert_eq!(all.len(), 1);
        assert!(all[0].cleared_at.is_some());
        drop(conn);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn checkpoint_leaves_main_database_file_self_contained() {
        let base = temp_base("checkpoint");
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("sai-prints.db");
        {
            let conn = db::open(&path).unwrap();
            conn.execute(
                "INSERT INTO parties (id, type, name, created) VALUES ('c1', 'c', 'Meera', '2026-01-01')",
                [],
            )
            .unwrap();
            checkpoint(&conn);

            // Copy only the main .db file (no -wal/-shm) while the connection is still open:
            // after a truncating checkpoint the copy must already contain the new row.
            let copy_path = base.join("copy-only-main.db");
            std::fs::copy(&path, &copy_path).unwrap();
            let copy = Connection::open(&copy_path).unwrap();
            let name: String = copy
                .query_row("SELECT name FROM parties WHERE id = 'c1'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(name, "Meera");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn legacy_database_is_copied_once_to_portable_location() {
        let base = temp_base("migrate");
        let legacy_dir = base.join("legacy");
        let portable_dir = base.join("portable");
        std::fs::create_dir_all(&legacy_dir).unwrap();
        std::fs::create_dir_all(&portable_dir).unwrap();
        let legacy = legacy_dir.join("sai-prints.db");
        {
            let conn = db::open(&legacy).unwrap();
            conn.execute(
                "INSERT INTO parties (id, type, name, created) VALUES ('c1', 'c', 'Asha', '2026-01-01')",
                [],
            )
            .unwrap();
        }

        let target = portable_dir.join("sai-prints.db");
        migrate_legacy_db(&legacy_dir, &target);
        assert!(target.exists());
        {
            let conn = db::open(&target).unwrap();
            let b = commands::bootstrap::build_bootstrap(&conn).unwrap();
            assert_eq!(b.rates.len(), 91);
            assert_eq!(b.cust.len(), 1);
            assert_eq!(b.cust[0].name, "Asha");
        }

        // An existing portable database is never overwritten by the legacy copy.
        {
            let conn = Connection::open(&target).unwrap();
            conn.execute("UPDATE parties SET name = 'Asha P' WHERE id = 'c1'", [])
                .unwrap();
        }
        migrate_legacy_db(&legacy_dir, &target);
        {
            let conn = Connection::open(&target).unwrap();
            let name: String = conn
                .query_row("SELECT name FROM parties WHERE id = 'c1'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(name, "Asha P");
        }

        let _ = std::fs::remove_dir_all(&base);
    }
}
