# Sai Prints — Digital Business Ledger

Offline Windows desktop ledger app for **Sai Prints** (customers, suppliers, transactions,
pending bills, cash book, reports, reminders, inventory, expenses, staff and notifications).
Built with Tauri 2 + Rust + SQLite; the UI matches the original single-file HTML app.

## Run it

1. Download this repository (**Code → Download ZIP**) or just **`Sai Prints.exe`** from this folder.
2. Double-click **`Sai Prints.exe`** — no installation needed, works offline.
3. Sign in with username `admin` and password `admin`.

## Where your data is stored

- On first launch the app creates **`data\sai-prints.db`** in the same folder as `Sai Prints.exe`
  (in this repo: `D:\baka book\data\sai-prints.db`).
- Everything you enter stays in that database between sessions — closing and reopening the app
  keeps all customers, transactions, settings, etc.
- **Moving the app:** always keep `Sai Prints.exe` and its `data` folder together. If you copy only
  the exe to another folder, Windows runs a fresh copy with a new empty database.
- **Never lose data:** use **Settings → Backup** inside the app (saves a JSON backup to Downloads),
  or close the app and copy the whole folder including `data\`.
- **GitHub:** `data/` and all `*.db*` files are ignored in `.gitignore`, so your personal ledger
  data is never committed. Everyone who downloads the repo starts with their own empty database.

Exports (report CSVs, backups) are saved to your Windows **Downloads** folder.

## Requirements

- Windows 10 or 11 (64-bit).
- Microsoft Edge WebView2 Runtime — already present on Windows 11 and up-to-date Windows 10.
  If the app does not open, install "WebView2 Runtime" from Microsoft (free).
- The exe is not code-signed. If Windows SmartScreen shows a warning, click
  **More info → Run anyway**.

## Source code

The full source (Rust/Tauri backend, HTML/CSS/JS frontend) is in [`sai-prints-ledger/`](sai-prints-ledger/README.md),
with development and build instructions in its README. The **`Sai Prints.exe`** at the repo root is
the ready-to-run portable build.
