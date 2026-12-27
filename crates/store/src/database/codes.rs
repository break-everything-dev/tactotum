//! Codes that a phone may have refused. Only that it has, and never the code.

use rusqlite::params;
use tactotum_core::phone::PhoneId;

use super::Database;
use crate::StoreError;

/// A code was sent to a phone, and nobody has heard that it was right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    /// It had its second chance already, so only a new code helps.
    pub for_good: bool,
}

fn refused(phone: &PhoneId) -> String {
    format!("code refused/{}", phone.0)
}

fn second_chance(phone: &PhoneId) -> String {
    format!("code had its second chance/{}", phone.0)
}

impl Database {
    /// Whether the code of a phone must not be sent.
    pub fn refused_code(&self, phone: &PhoneId) -> Result<Option<Refused>, StoreError> {
        let connection = self.lock();
        let is_on = |name: String| -> Result<bool, StoreError> {
            let sql = "SELECT count(*) FROM switches WHERE name = ?1";
            Ok(connection.query_row(sql, [name], |row| row.get::<_, u32>(0))? > 0)
        };
        if !is_on(refused(phone))? {
            return Ok(None);
        }
        Ok(Some(Refused { for_good: is_on(second_chance(phone))? }))
    }

    /// The code of a phone is about to be sent. It counts as refused until somebody says otherwise, so that it is not
    /// sent again if nobody lives to hear the answer. This is on the disk when it returns, and survives a loss of power.
    pub fn code_is_tried(&self, phone: &PhoneId) -> Result<(), StoreError> {
        let connection = self.lock();
        connection.pragma_update(None, "synchronous", "full")?;
        let written =
            connection.execute("INSERT OR IGNORE INTO switches (name) VALUES (?1)", [refused(phone)]);
        connection.pragma_update(None, "synchronous", "normal")?;
        written?;
        Ok(())
    }

    /// The phone has not refused the code: it was right, or it was not tried at all.
    pub fn code_was_not_refused(&self, phone: &PhoneId) -> Result<(), StoreError> {
        self.lock().execute("DELETE FROM switches WHERE name = ?1", [refused(phone)])?;
        Ok(())
    }

    /// Somebody has unlocked the phone by hand, so a code that was refused may be tried once more. Only once for each
    /// code: whoever unlocks with a finger does not make the phone forget how many wrong codes it has seen. Returns
    /// whether that changes anything.
    pub fn give_code_a_second_chance(&self, phone: &PhoneId) -> Result<bool, StoreError> {
        if self.refused_code(phone)? != Some(Refused { for_good: false }) {
            return Ok(false);
        }
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute("INSERT OR IGNORE INTO switches (name) VALUES (?1)", [second_chance(phone)])?;
        change.execute("DELETE FROM switches WHERE name = ?1", [refused(phone)])?;
        change.commit()?;
        Ok(true)
    }

    /// There is a new code, or none any more.
    pub fn code_is_new(&self, phone: &PhoneId) -> Result<(), StoreError> {
        let sql = "DELETE FROM switches WHERE name IN (?1, ?2)";
        self.lock().execute(sql, params![refused(phone), second_chance(phone)])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_refused_until_somebody_says_otherwise_also_after_a_restart() {
        let home = tempfile::tempdir().unwrap();
        let open = || Database::open(&home.path().join("x.sqlite")).unwrap();
        let (phone, other) = (PhoneId("one".into()), PhoneId("two".into()));
        assert_eq!(open().refused_code(&phone).unwrap(), None);
        open().code_is_tried(&phone).unwrap();
        assert_eq!(open().refused_code(&phone).unwrap(), Some(Refused { for_good: false }));
        assert_eq!(open().refused_code(&other).unwrap(), None);
        open().code_was_not_refused(&phone).unwrap();
        assert_eq!(open().refused_code(&phone).unwrap(), None);
    }

    #[test]
    fn there_is_one_second_chance_for_each_code() {
        let database = Database::in_memory().unwrap();
        let phone = PhoneId("one".into());
        assert!(!database.give_code_a_second_chance(&phone).unwrap(), "nothing was refused");
        database.code_is_tried(&phone).unwrap();
        assert!(database.give_code_a_second_chance(&phone).unwrap());
        assert_eq!(database.refused_code(&phone).unwrap(), None);
        database.code_is_tried(&phone).unwrap();
        assert!(!database.give_code_a_second_chance(&phone).unwrap());
        assert_eq!(database.refused_code(&phone).unwrap(), Some(Refused { for_good: true }));
        database.code_is_new(&phone).unwrap();
        database.code_is_tried(&phone).unwrap();
        assert_eq!(database.refused_code(&phone).unwrap(), Some(Refused { for_good: false }));
    }
}
