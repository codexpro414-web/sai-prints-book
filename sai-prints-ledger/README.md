# Sai Prints — Digital Business Ledger (Desktop)

Offline Windows desktop app for **Sai Prints**, built with **Tauri 2 + Rust + SQLite**.
The UI is the original single-file HTML app split into `index.html`, `styles.css` and
`js/app.js`, with its `localStorage` persistence replaced by a Rust/SQLite backend.

- No internet connection is required to run.
- SQLite is compiled into the executable (`rusqlite` with `bundled`) — no external DLLs.
- **Portable**: the app and its database live in this folder — nothing is installed elsewhere.

## Run it (no installation)

The ready-to-run app is **`Sai Prints.exe`** in the repository root
(`D:\baka book\Sai Prints.exe`, i.e. `..\Sai Prints.exe` relative to this folder).

1. Double-click **`Sai Prints.exe`** in the repository root.
2. Sign in with username `admin` and password `admin`.

On first launch the app creates `data\sai-prints.db` next to the exe (in this repository:
`D:\baka book\data\sai-prints.db`). Everything you enter stays in that file inside the app
folder. Keep `Sai Prints.exe` and its `data` folder together when moving the app.

- Requires Windows 10/11 (64-bit) and the Microsoft Edge WebView2 Runtime (already
  included with Windows 11 and up-to-date Windows 10; if the app does not open, install
  "WebView2 Runtime" from Microsoft).
- The exe is not code-signed. If Windows SmartScreen appears on another PC, choose
  **More info → Run anyway**.
- CSV / JSON exports (Backup, report CSVs) are saved to the Windows **Downloads** folder,
  just like browser downloads were before.

## Database

| | |
|---|---|
| Location | `<folder of Sai Prints.exe>\data\sai-prints.db` — in this repo `D:\baka book\data\sai-prints.db` (next to `Sai Prints.exe`), created on first launch |
| Fallback | `%APPDATA%\com.saiprints.ledger\sai-prints.db`, used only when the exe folder is read-only (e.g. installed under `Program Files`). An existing database from an older build at that location is copied once into the portable `data` folder. |
| Mode | WAL journal, foreign keys ON |
| Schema | `src-tauri/src/schema.sql` (embedded with `include_str!`) |
| Seed | 1 `settings` row + 91 `rate_items` on first launch only (`meta.rates_seeded`) |

Tables: `meta`, `settings`, `parties`, `transactions`, `transaction_items`,
`rate_items`, `inventory_items`, `expenses`, `staff`, `notifications`, `reminders`,
`trash`.

Design notes:

- `parties` holds customers (`type='c'`, id `c<ms>`) and suppliers (`type='s'`, id `s<ms>`).
- `transactions.party_id` is either `parties.id` or the virtual walk-in customer `cwalk`
  (no FK, checked in Rust). `amt` is money actually moved, `pend` the unpaid part of the
  bill; `sale` is tri-state: `1` sale, `0` payment of an old pending amount, `NULL` n/a.
- Bill line items live in `transaction_items` (from the rate list).
- **Pending** bills are not stored — they are derived in the frontend by FIFO allocation,
  exactly as in the original app.
- Deletes are soft: `delete_party`, `delete_transaction`, `delete_item`, `delete_expense`
  write a lossless JSON snapshot into `trash`; `restore_trash` re-inserts with original ids.
- Deleted Records page: **Clear** on a row and **Clear All** in the header set `trash.cleared_at`
  (records leave the restorable list but stay archived for the CSV export history). **Export CSV**
  includes both Uncleared and Cleared records with deleted and cleared date/time columns.
- The data folder is chosen in `src-tauri/src/lib.rs` (`pick_data_dir`): portable
  `<exe folder>\data` first, `%APPDATA%\com.saiprints.ledger` only as a fallback.

## Project layout

The ready-to-run exe and its database live at the repository root (`..\Sai Prints.exe` and
`..\data\`), outside this source folder.

```
sai-prints-ledger/
├─ package.json / package-lock.json     # @tauri-apps/cli
├─ src/                                 # frontendDist (loaded directly, no bundler)
│  ├─ index.html                        # original body markup
│  ├─ styles.css                        # original CSS verbatim (fonts embedded)
│  └─ js/
│     ├─ api.js                         # invoke() wrappers -> window.API
│     └─ app.js                         # original logic; persistence via window.API
└─ src-tauri/
   ├─ Cargo.toml / build.rs / tauri.conf.json
   ├─ capabilities/default.json
   ├─ icons/
   └─ src/
      ├─ main.rs / lib.rs               # Tauri builder, portable data dir, managed Db, commands
      ├─ db.rs                          # open DB, PRAGMAs, schema, seed
      ├─ schema.sql
      ├─ models.rs / format.rs / rates_seed.rs
      └─ commands/
         ├─ bootstrap.rs                # bootstrap, reset_all, db_path
         ├─ parties.rs                  # CRUD + import + soft delete
         ├─ transactions.rs             # save (create/update) + items + notifications, soft delete
         ├─ inventory.rs                # items, stock adjust (low-stock notification), soft delete
         ├─ expenses.rs / staff.rs      # CRUD
         ├─ notifications.rs / reminders.rs
         ├─ trash.rs                    # list, restore, purge
         ├─ settings.rs                 # settings, toggles, list_rates
         └─ system.rs                   # write_export, open_external
```

## Tauri commands

| Area | Commands |
|---|---|
| App | `bootstrap`, `reset_all`, `db_path`, `write_export`, `open_external` |
| Parties | `list_parties`, `get_party`, `create_party`, `update_party`, `delete_party`, `import_parties` |
| Transactions | `list_transactions`, `get_transaction`, `save_transaction`, `delete_transaction` |
| Inventory | `list_items`, `create_item`, `update_item`, `adjust_stock`, `delete_item` |
| Expenses | `list_expenses`, `create_expense`, `update_expense`, `delete_expense` |
| Staff | `list_staff`, `create_staff`, `update_staff`, `toggle_attendance`, `delete_staff` |
| Notifications | `list_notifications`, `add_notification`, `mark_notification_read`, `mark_all_read`, `delete_notification` |
| Reminders | `set_reminder`, `set_reminders`, `clear_reminder` |
| Trash | `list_trash`, `list_trash_all`, `restore_trash`, `purge_trash`, `clear_trash`, `clear_all_trash` |
| Settings | `get_settings`, `save_settings`, `toggle_setting`, `list_rates` |

## How persistence works

1. On startup `refresh()` calls `bootstrap()` and fills the original in-memory cache `st`
   (`cust, supp, tx, items, exp, staff, notif, trash, settings, rem`) and `RATES`.
2. Every form/button handler validates in JS exactly like before, then awaits the matching
   Rust command, re-runs `refresh()` and re-renders.
3. All derived screens (balances, status badges, FIFO pending, cash book, reports, charts,
   CSV builders) are the original frontend code untouched.
4. Browser-only APIs replaced:
   - CSV/JSON downloads → `write_export` (saves into **Downloads**, never overwrites —
     appends ` (1)`, ` (2)` …)
   - WhatsApp / SMS reminders → `open_external` (validates `https/http/sms/mailto/tel`)
   - `localStorage` → SQLite via Rust commands
5. Login is unchanged: client-side `admin` / `admin` (stored in `sessionStorage`).

## Development

Requirements: Rust (MSVC toolchain), Node.js + npm, WebView2 Runtime.

```powershell
npm.cmd install                 # only needed once
npm.cmd run tauri dev           # run in development
cargo test --manifest-path src-tauri\Cargo.toml --lib
```

In development the database is created under `src-tauri\target\debug\data\`.

## Build

```powershell
npm.cmd run tauri build -- --no-bundle   # standalone exe, fastest
npm.cmd run tauri build                  # exe + NSIS installer
```

Outputs:

- `src-tauri\target\release\sai-prints-ledger.exe` — standalone exe
- `..\Sai Prints.exe` — the committed copy at the repository root under a friendly name.
  Refresh it after rebuilding:
  `Copy-Item "src-tauri\target\release\sai-prints-ledger.exe" "..\Sai Prints.exe" -Force`
- `src-tauri\target\release\bundle\nsis\*-setup.exe` — installer (only with the full build
  `npm.cmd run tauri build`)

Note: the frontend files (`src\index.html`, `src\styles.css`, `src\js\*`) are embedded into
the exe at compile time. After editing them, rebuild (a plain `cargo build` may not notice
the change; run `cargo clean --manifest-path src-tauri\Cargo.toml -p sai-prints-ledger --release`
first or use `npm.cmd run tauri build -- --no-bundle`).

## Sharing on GitHub

The built app is committed at the repository root (`..\Sai Prints.exe`), so anyone who clones
or downloads this repository can run it directly — no Rust, Node.js or build tools needed.

- `..\Sai Prints.exe` is a single self-contained file (~6.6 MB). Keep only this one copy of
  the exe: each copy keeps its own `data\` database, so two copies look like lost data.
- `..\data\` (the database created when the app runs) is in the root `.gitignore` and is
  **not** committed, so every user starts with their own empty ledger.
- `node_modules/` and `src-tauri/target/` are git-ignored too.

From the repository root (`D:\baka book`):

```powershell
git add .
git commit -m "Sai Prints desktop ledger app"
git branch -M main
git remote add origin https://github.com/<your-username>/<repo-name>.git
git push -u origin main
```

Optional: on GitHub you can also create a Release and attach `Sai Prints.exe` so users can
download just the exe. After changing code, rebuild, refresh `..\Sai Prints.exe` (see Build)
and commit again.

## Data safety

- **Backup**: Settings → Backup writes `sai-prints-backup.json` to Downloads
  (same 10-key snapshot format as before: `trash, cust, supp, tx, items, exp, staff,
  notif, settings, rem`).
- **Backup / move to another PC**: close the app and copy the `data` folder
  (`..\data` next to `..\Sai Prints.exe`) together with the exe — or copy
  `..\data\sai-prints.db*`.
- **Clear all data**: Settings → Clear removes all records (including the cleared Deleted
  Records archive) and resets settings, keeping the seeded rate list. It cannot be undone.
