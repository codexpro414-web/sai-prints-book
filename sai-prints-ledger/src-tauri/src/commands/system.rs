use super::e;
use std::path::{Path, PathBuf};
use tauri::Manager;

/// Keeps only a safe base file name (no directories, no reserved characters).
fn sanitize_name(filename: &str) -> Result<String, String> {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control())
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return Err("Invalid file name".into());
    }
    Ok(cleaned)
}

/// Avoids overwriting an existing export by appending " (1)", " (2)" ... like a browser download.
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 1..10_000u32 {
        let cand = dir.join(format!("{stem} ({n}){ext}"));
        if !cand.exists() {
            return cand;
        }
    }
    first
}

/// Saves an exported CSV / JSON backup to the user's Downloads folder (falls back to
/// Documents, then the app data folder). Returns the full path that was written.
#[tauri::command]
pub fn write_export(
    app: tauri::AppHandle,
    filename: String,
    content: String,
) -> Result<String, String> {
    let name = sanitize_name(&filename)?;
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(e)?;
    std::fs::create_dir_all(&dir).map_err(e)?;
    let target = unique_path(&dir, &name);
    std::fs::write(&target, content.as_bytes()).map_err(e)?;
    Ok(target.to_string_lossy().to_string())
}

/// Opens a WhatsApp / SMS / mailto / tel / http(s) link with the system default handler.
/// Anything else is rejected so the webview can never launch arbitrary programs.
#[tauri::command]
pub fn open_external(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let u = url.trim();
    let lower = u.to_ascii_lowercase();
    let allowed = lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("sms:")
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:");
    if !allowed {
        return Err("Unsupported link".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(u.to_string(), None::<&str>).map_err(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_sanitized() {
        assert_eq!(sanitize_name("sai-prints-2026-12.csv").unwrap(), "sai-prints-2026-12.csv");
        assert_eq!(sanitize_name("../secret.json").unwrap(), "secret.json");
        assert_eq!(sanitize_name("C:\\temp\\a:b?.csv").unwrap(), "ab.csv");
        assert!(sanitize_name("..").is_err());
        assert!(sanitize_name("  ").is_err());
    }
}
