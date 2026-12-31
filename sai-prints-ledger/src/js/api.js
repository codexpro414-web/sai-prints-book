/*
 * Sai Prints - thin wrappers around the Rust Tauri commands.
 * Loaded before js/app.js. Every function returns a Promise.
 * The Rust backend is the single source of truth (SQLite).
 */
(function () {
  'use strict';

  var invoke = function (cmd, args) {
    if (!window.__TAURI__ || !window.__TAURI__.core) {
      return Promise.reject(new Error('Tauri runtime is not available'));
    }
    return window.__TAURI__.core.invoke(cmd, args || {});
  };

  // Tauri rejects with the plain error string returned by the Rust command.
  window.errMsg = function (err) {
    if (!err) return 'Something went wrong';
    if (typeof err === 'string') return err;
    return err.message || String(err);
  };

  window.API = {
    // ---- bootstrap / whole-app
    bootstrap: function () { return invoke('bootstrap'); },
    resetAll: function () { return invoke('reset_all'); },
    dbPath: function () { return invoke('db_path'); },

    // ---- exports & external links
    writeExport: function (filename, content) { return invoke('write_export', { filename: filename, content: content }); },
    openExternal: function (url) { return invoke('open_external', { url: url }); },

    // ---- parties
    createParty: function (input) { return invoke('create_party', { input: input }); },
    updateParty: function (id, input) { return invoke('update_party', { id: id, input: input }); },
    deleteParty: function (id) { return invoke('delete_party', { id: id }); },
    importParties: function (kind, rows) { return invoke('import_parties', { kind: kind, rows: rows }); },

    // ---- transactions
    saveTransaction: function (input) { return invoke('save_transaction', { input: input }); },
    deleteTransaction: function (id) { return invoke('delete_transaction', { id: id }); },

    // ---- inventory
    createItem: function (input) { return invoke('create_item', { input: input }); },
    adjustStock: function (id, delta) { return invoke('adjust_stock', { id: id, delta: delta }); },
    deleteItem: function (id) { return invoke('delete_item', { id: id }); },

    // ---- expenses
    createExpense: function (input) { return invoke('create_expense', { input: input }); },
    deleteExpense: function (id) { return invoke('delete_expense', { id: id }); },

    // ---- staff
    createStaff: function (input) { return invoke('create_staff', { input: input }); },
    toggleAttendance: function (id) { return invoke('toggle_attendance', { id: id }); },

    // ---- notifications
    markAllRead: function () { return invoke('mark_all_read'); },

    // ---- reminders
    setReminder: function (partyId, date) { return invoke('set_reminder', { partyId: partyId, date: date }); },
    setReminders: function (ids, date) { return invoke('set_reminders', { ids: ids, date: date }); },

    // ---- trash
    restoreTrash: function (id) { return invoke('restore_trash', { id: id }); },
    clearTrash: function (id) { return invoke('clear_trash', { id: id }); },
    clearAllTrash: function () { return invoke('clear_all_trash'); },
    listTrashAll: function () { return invoke('list_trash_all'); },

    // ---- settings
    saveSettings: function (input) { return invoke('save_settings', { input: input }); },
    toggleSetting: function (key) { return invoke('toggle_setting', { key: key }); }
  };
})();
