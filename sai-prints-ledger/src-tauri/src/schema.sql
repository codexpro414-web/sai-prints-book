-- Sai Prints digital business ledger - SQLite schema (schema_version = 2)
-- Executed on every launch with IF NOT EXISTS; data is created once on first launch.

CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
  id         INTEGER PRIMARY KEY CHECK (id = 1),
  biz        TEXT    NOT NULL DEFAULT 'Sai Prints',
  owner      TEXT    NOT NULL DEFAULT '',
  phone      TEXT    NOT NULL DEFAULT '',
  gst        TEXT    NOT NULL DEFAULT '',
  addr       TEXT    NOT NULL DEFAULT '',
  cur        TEXT    NOT NULL DEFAULT 'INR' CHECK (cur IN ('INR','USD','AED')),
  open_cash  REAL    NOT NULL DEFAULT 0 CHECK (open_cash >= 0),
  remind     INTEGER NOT NULL DEFAULT 1 CHECK (remind IN (0,1)),
  wa         INTEGER NOT NULL DEFAULT 1 CHECK (wa IN (0,1)),
  updated_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- Customers (type 'c', id 'c<epoch_ms>') and Suppliers (type 's', id 's<epoch_ms>')
CREATE TABLE IF NOT EXISTS parties (
  id           TEXT PRIMARY KEY,
  type         TEXT NOT NULL CHECK (type IN ('c','s')),
  name         TEXT NOT NULL,
  company      TEXT NOT NULL DEFAULT '',
  mobile       TEXT NOT NULL DEFAULT '',
  email        TEXT NOT NULL DEFAULT '',
  product      TEXT NOT NULL DEFAULT '',
  gst          TEXT NOT NULL DEFAULT '',
  addr         TEXT NOT NULL DEFAULT '',
  notes        TEXT NOT NULL DEFAULT '',
  credit_limit REAL NOT NULL DEFAULT 0 CHECK (credit_limit >= 0),
  created      TEXT NOT NULL DEFAULT '',
  CHECK (substr(id,1,1) = type)
);
CREATE INDEX IF NOT EXISTS idx_parties_type ON parties(type);
CREATE INDEX IF NOT EXISTS idx_parties_name ON parties(name);

-- Ledger transactions. party_id = parties.id or 'cwalk' (virtual walk-in customer).
-- amt = cash actually moved; pend = unpaid part; amt + pend = bill total.
-- sale: 1 = sale/credit bill to customer, 0 = payment of an old pending amount, NULL = n/a.
CREATE TABLE IF NOT EXISTS transactions (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  party_id   TEXT NOT NULL,
  kind       TEXT NOT NULL CHECK (kind IN ('got','gave')),
  amt        REAL NOT NULL CHECK (amt >= 0),
  pend       REAL NOT NULL DEFAULT 0 CHECK (pend >= 0),
  sale       INTEGER CHECK (sale IN (0,1)),
  date       TEXT NOT NULL,
  time       TEXT NOT NULL DEFAULT '',
  mode       TEXT NOT NULL DEFAULT 'Cash' CHECK (mode IN ('Cash','UPI','Bank','Cheque')),
  bill       TEXT NOT NULL DEFAULT '',
  note       TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_tx_party ON transactions(party_id);
CREATE INDEX IF NOT EXISTS idx_tx_date  ON transactions(date);

-- Bill line items: {code, name, rate, qty} picked from the printing rate list
CREATE TABLE IF NOT EXISTS transaction_items (
  tx_id   INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
  line_no INTEGER NOT NULL,
  code    TEXT NOT NULL,
  name    TEXT NOT NULL,
  rate    REAL NOT NULL CHECK (rate >= 0),
  qty     REAL NOT NULL CHECK (qty > 0),
  PRIMARY KEY (tx_id, line_no)
);

-- 91 printing rates, seeded once (code is NOT unique: 314 appears twice in the source UI)
CREATE TABLE IF NOT EXISTS rate_items (
  id   INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL,
  name TEXT NOT NULL UNIQUE,
  rate REAL NOT NULL CHECK (rate >= 0)
);
CREATE INDEX IF NOT EXISTS idx_rate_code ON rate_items(code);

-- Inventory Management items
CREATE TABLE IF NOT EXISTS inventory_items (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL,
  stock      REAL NOT NULL DEFAULT 0 CHECK (stock >= 0),
  price      REAL NOT NULL DEFAULT 0 CHECK (price >= 0),
  min_stock  REAL NOT NULL DEFAULT 5 CHECK (min_stock >= 0),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS expenses (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  title      TEXT NOT NULL,
  amt        REAL NOT NULL CHECK (amt > 0),
  cat        TEXT NOT NULL DEFAULT 'Other',
  date       TEXT NOT NULL,
  mode       TEXT NOT NULL DEFAULT 'Cash' CHECK (mode IN ('Cash','UPI','Bank','Cheque')),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_exp_date ON expenses(date);

CREATE TABLE IF NOT EXISTS staff (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL,
  role       TEXT NOT NULL DEFAULT 'Staff',
  sal        REAL NOT NULL DEFAULT 0 CHECK (sal >= 0),
  adv        REAL NOT NULL DEFAULT 0 CHECK (adv >= 0),
  present    INTEGER NOT NULL DEFAULT 1 CHECK (present IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS notifications (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  title      TEXT NOT NULL,
  message    TEXT NOT NULL,
  color      TEXT NOT NULL DEFAULT 'pri' CHECK (color IN ('cr','db','pri')),
  hours_ago  INTEGER NOT NULL DEFAULT 0,
  is_read    INTEGER NOT NULL DEFAULT 0 CHECK (is_read IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- party_id -> 'YYYY-MM-DD' of the last reminder
CREATE TABLE IF NOT EXISTS reminders (
  party_id    TEXT PRIMARY KEY,
  reminded_on TEXT NOT NULL
);

-- Deleted Records: lossless snapshots so Restore keeps original ids.
-- cleared_at NULL = uncleared (shown in Deleted Records, can be restored);
-- cleared_at set  = cleared (cannot be restored, kept for the CSV export history).
CREATE TABLE IF NOT EXISTS trash (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  type       TEXT NOT NULL CHECK (type IN ('Transaction','Customer','Supplier','Item','Expense')),
  name       TEXT NOT NULL,
  info       TEXT NOT NULL DEFAULT '',
  data_json  TEXT NOT NULL,
  tx_json    TEXT,
  deleted_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  cleared_at TEXT
);
