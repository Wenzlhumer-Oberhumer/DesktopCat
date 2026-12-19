//! Play money only. Every booking is one SQL transaction: the CHECK(balance >= 0) constraint
//! makes overdrafts impossible, and each change writes exactly one ledger row per account.

use crate::memory_store::MemoryStore;
use rusqlite::{params, Transaction};

/// Proof that the player confirmed this trade/loan in the UI. Created only by a confirm click
/// (`Consent::confirmed()`); automatic systems (absence feeding, wages) use `Consent::automatic`,
/// which `trade`/`loan` refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent {
    by_player: bool,
}

impl Consent {
    /// Call only from a player's confirm button.
    pub fn confirmed() -> Self {
        Consent { by_player: true }
    }
    pub fn automatic() -> Self {
        Consent { by_player: false }
    }
    pub fn by_player(self) -> bool {
        self.by_player
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MoneyError {
    NoConsent,
    Insufficient,
    Invalid,
    Db(String),
}

impl std::fmt::Display for MoneyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            MoneyError::NoConsent => crate::dialogs::bi("Nicht bestätigt", "Not confirmed"),
            MoneyError::Insufficient => crate::dialogs::bi("Nicht genug Geld", "Not enough money"),
            MoneyError::Invalid => crate::dialogs::bi("Ungültig", "Invalid"),
            MoneyError::Db(e) => e,
        })
    }
}

impl From<rusqlite::Error> for MoneyError {
    fn from(e: rusqlite::Error) -> Self {
        // The CHECK constraint is how an overdraft surfaces.
        if e.to_string().contains("CHECK") {
            MoneyError::Insufficient
        } else {
            MoneyError::Db(e.to_string())
        }
    }
}

pub fn balance(store: &MemoryStore, account: &str) -> i64 {
    store
        .with_db(|db| db.query_row("SELECT COALESCE((SELECT balance FROM accounts WHERE id=?1), 0)", [account], |r| r.get(0)))
        .unwrap_or(0)
}

/// Adds `delta` to one account inside an open transaction and writes its ledger row.
pub(crate) fn book(tx: &Transaction, account: &str, delta: i64, memo: &str, reference: Option<&str>) -> Result<(), MoneyError> {
    if delta == 0 {
        return Ok(());
    }
    // Not an upsert: SQLite checks CHECK(balance >= 0) on the INSERT values before resolving the
    // conflict, so a debit would always fail.
    if tx.execute("UPDATE accounts SET balance = balance + ?2 WHERE id = ?1", params![account, delta])? == 0 {
        tx.execute("INSERT INTO accounts(id, balance) VALUES (?1, ?2)", params![account, delta])?;
    }
    let bal: i64 = tx.query_row("SELECT balance FROM accounts WHERE id=?1", [account], |r| r.get(0))?;
    tx.execute(
        "INSERT INTO ledger(ts, account, delta, balance, memo, ref) VALUES (strftime('%s','now'), ?1, ?2, ?3, ?4, ?5)",
        params![account, delta, bal, memo, reference],
    )?;
    Ok(())
}

/// Moves money. `None` is the outside world (shops, employers). Trades need player consent.
pub fn transfer(
    store: &MemoryStore,
    from: Option<&str>,
    to: Option<&str>,
    amount: i64,
    memo: &str,
    consent: Consent,
) -> Result<(), MoneyError> {
    if amount <= 0 || from == to {
        return Err(MoneyError::Invalid);
    }
    // Paying out of a player's account always needs their confirmation.
    if from.is_some() && !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            let r = (|| {
                if let Some(f) = from {
                    book(&tx, f, -amount, memo, to)?;
                }
                if let Some(t) = to {
                    book(&tx, t, amount, memo, from)?;
                }
                Ok::<_, MoneyError>(())
            })();
            match r {
                Ok(()) => tx.commit().map(|_| Ok(())),
                Err(e) => Ok(Err(e)), // dropped tx rolls back
            }
        })
        .map_err(MoneyError::from)?
}

/// Automatic spending the player enabled in settings (absence care). Never a trade.
pub(crate) fn auto_debit(store: &MemoryStore, from: &str, amount: i64, memo: &str) -> bool {
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            if book(&tx, from, -amount, memo, None).is_err() {
                return Ok(false);
            }
            tx.commit()?;
            Ok(true)
        })
        .unwrap_or(false)
}

/// Income from the world (wages, dividends, quest rewards).
pub fn earn(store: &MemoryStore, to: &str, amount: i64, memo: &str) {
    let _ = transfer(store, None, Some(to), amount, memo, Consent::automatic());
}

pub fn ledger(store: &MemoryStore, account: Option<&str>, limit: i64) -> Vec<(f64, String, i64, i64, String)> {
    store
        .with_db(|db| {
            let mut st = db.prepare(
                "SELECT ts, account, delta, balance, memo FROM ledger WHERE ?1 IS NULL OR account = ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = st
                .query_map(params![account, limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default()
}

// ---------- inventory ----------

pub fn qty(store: &MemoryStore, owner: &str, item: &str) -> i64 {
    store
        .with_db(|db| db.query_row("SELECT COALESCE((SELECT qty FROM inventory WHERE owner=?1 AND item=?2), 0)", [owner, item], |r| r.get(0)))
        .unwrap_or(0)
}

pub fn items(store: &MemoryStore, owner: &str) -> Vec<(String, i64)> {
    store
        .with_db(|db| {
            let mut st = db.prepare("SELECT item, qty FROM inventory WHERE owner=?1 AND qty > 0 ORDER BY item")?;
            let rows = st.query_map([owner], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default()
}

pub(crate) fn add_item(tx: &Transaction, owner: &str, item: &str, n: i64) -> Result<(), MoneyError> {
    tx.execute(
        "INSERT INTO inventory(owner, item, qty) VALUES (?1, ?2, ?3) ON CONFLICT(owner, item) DO UPDATE SET qty = qty + ?3",
        params![owner, item, n],
    )?;
    Ok(())
}

/// Takes one item from the pet's own stock, else from the shared pantry. False if none.
pub fn take_item(store: &MemoryStore, pet_owner: &str, item: &str) -> bool {
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            for owner in [pet_owner, "shared"] {
                if tx.execute("UPDATE inventory SET qty = qty - 1 WHERE owner=?1 AND item=?2 AND qty > 0", [owner, item])? == 1 {
                    tx.commit()?;
                    return Ok(true);
                }
            }
            Ok(false)
        })
        .unwrap_or(false)
}

/// Gift/lend an item between owners (pet ids or "shared"). Needs the player's OK.
pub fn give_item(store: &MemoryStore, from: &str, to: &str, item: &str, consent: Consent) -> Result<(), MoneyError> {
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            if tx.execute("UPDATE inventory SET qty = qty - 1 WHERE owner=?1 AND item=?2 AND qty > 0", [from, item])? != 1 {
                return Ok(Err(MoneyError::Insufficient));
            }
            if let Err(e) = add_item(&tx, to, item, 1) {
                return Ok(Err(e));
            }
            tx.commit()?;
            Ok(Ok(()))
        })
        .map_err(MoneyError::from)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfers_are_atomic_and_need_consent() {
        let store = crate::game::test_store("money");
        assert_eq!(balance(&store, "bank"), 50);
        assert_eq!(balance(&store, "cash:1"), 25);
        // No consent → nothing happens.
        assert_eq!(transfer(&store, Some("cash:1"), Some("bank"), 5, "x", Consent::automatic()), Err(MoneyError::NoConsent));
        // Overdraft → rolled back on both sides, no ledger rows.
        let rows = ledger(&store, None, 100).len();
        assert_eq!(transfer(&store, Some("cash:1"), Some("bank"), 26, "x", Consent::confirmed()), Err(MoneyError::Insufficient));
        assert_eq!((balance(&store, "cash:1"), balance(&store, "bank")), (25, 50));
        assert_eq!(ledger(&store, None, 100).len(), rows);
        // Valid → both legs + two ledger rows, sum preserved.
        transfer(&store, Some("cash:1"), Some("bank"), 10, "Sparen", Consent::confirmed()).unwrap();
        assert_eq!((balance(&store, "cash:1"), balance(&store, "bank")), (15, 60));
        assert_eq!(ledger(&store, None, 100).len(), rows + 2);
        assert_eq!(transfer(&store, Some("bank"), Some("bank"), 1, "x", Consent::confirmed()), Err(MoneyError::Invalid));
        assert_eq!(transfer(&store, None, Some("bank"), -1, "x", Consent::confirmed()), Err(MoneyError::Invalid));
        assert!(!auto_debit(&store, "cash:1", 999, "x"));
        assert_eq!(balance(&store, "cash:1"), 15);
        // Items
        assert!(take_item(&store, "1", "food:kibble"));
        assert_eq!(qty(&store, "shared", "food:kibble"), 5);
        assert!(!take_item(&store, "1", "food:cake"));
        assert_eq!(give_item(&store, "shared", "1", "food:kibble", Consent::automatic()), Err(MoneyError::NoConsent));
        give_item(&store, "shared", "1", "food:kibble", Consent::confirmed()).unwrap();
        assert_eq!((qty(&store, "shared", "food:kibble"), qty(&store, "1", "food:kibble")), (4, 1));
    }
}
