//! An operation credential, independent of the installed Android user's lock.
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordRecord {
    version: u8,
    salt: [u8; 16],
    hash: [u8; 32],
}

impl std::fmt::Debug for PasswordRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordRecord([redacted])")
    }
}

impl PasswordRecord {
    pub fn create(password: &str) -> Result<Self> {
        ensure!(password.len() == 6 && password.bytes().all(|b| b.is_ascii_digit()), "Use exactly 6 digits");
        let mut salt = [0; 16];
        if getrandom::getrandom(&mut salt).is_err() { bail!("Secure randomness is unavailable"); }
        let mut record = Self::with_salt(password, salt)?;
        record.version = 2;
        Ok(record)
    }

    fn with_salt(password: &str, salt: [u8; 16]) -> Result<Self> {
        let mut hash = [0; 32];
        scrypt::scrypt(password.as_bytes(), &salt, &scrypt::Params::new(15, 8, 1, 32).expect("fixed parameters"), &mut hash)
            .map_err(|_| anyhow::anyhow!("Password derivation failed"))?;
        Ok(Self { version: 1, salt, hash })
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(matches!(self.version, 1 | 2), "Unsupported operation credential version");
        Ok(())
    }

    pub fn is_pin(&self) -> bool { self.version == 2 }

    pub fn verify(&self, password: &str) -> bool {
        if self.validate().is_err() || password.len() > 256 { return false; }
        let Ok(candidate) = Self::with_salt(password, self.salt) else { return false; };
        use subtle::ConstantTimeEq;
        bool::from(self.hash.ct_eq(&candidate.hash))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_credentials_accept_only_six_ascii_digits_and_keep_legacy_verification() {
        for invalid in ["12345", "1234567", "12345a", "１２３４５６", "12 456"] {
            assert!(PasswordRecord::create(invalid).is_err());
        }
        let pin = PasswordRecord::create("001234").unwrap();
        assert!(pin.is_pin());
        assert!(pin.verify("001234"));
        assert!(!pin.verify("1234"));
        let legacy = PasswordRecord::with_salt("old-independent-password", [3; 16]).unwrap();
        assert!(!legacy.is_pin());
        assert!(legacy.validate().is_ok());
        assert!(legacy.verify("old-independent-password"));
    }
    #[test]
    fn salted_records_verify_without_serializing_the_password() {
        let first = PasswordRecord::with_salt("operation-password", [1;16]).unwrap();
        let second = PasswordRecord::with_salt("operation-password", [2;16]).unwrap();
        assert_ne!(first, second);
        assert!(first.verify("operation-password"));
        assert!(!first.verify("wrong-password"));
        assert!(!serde_json::to_string(&first).unwrap().contains("operation-password"));
        assert!(!format!("{first:?}").contains("salt"));
    }
}
