use crate::{accounts::AccountLookup, login};

pub fn validate(username: &str, password: &str, lookup: &dyn AccountLookup) -> u8 {
    // Mirrors Kotlin `PasswordManager.validate`.
    if username.len() > 12 {
        return login::RESPONSE_LOGIN_SERVER_REJECTED_SESSION;
    }

    let password_hash = match lookup.password_hash(username) {
        Ok(v) => v,
        Err(_) => return login::RESPONSE_COULD_NOT_COMPLETE_LOGIN,
    };

    if !lookup.exists(username) {
        if password_hash.is_some() {
            return login::RESPONSE_ACCOUNT_DISABLED;
        }
        return login::RESPONSE_SUCCESS;
    }

    let Some(password_hash) = password_hash else {
        return login::RESPONSE_ACCOUNT_DISABLED;
    };

    match bcrypt::verify(password, &password_hash) {
        Ok(true) => login::RESPONSE_SUCCESS,
        Ok(false) => login::RESPONSE_INVALID_CREDENTIALS,
        Err(_) => login::RESPONSE_COULD_NOT_COMPLETE_LOGIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestLookup {
        exists: bool,
        hash: Option<String>,
    }

    impl AccountLookup for TestLookup {
        fn exists(&self, _username: &str) -> bool {
            self.exists
        }

        fn password_hash(&self, _username: &str) -> anyhow::Result<Option<String>> {
            Ok(self.hash.clone())
        }
    }

    #[test]
    fn validate_rejects_long_usernames() {
        let lookup = TestLookup {
            exists: false,
            hash: None,
        };
        assert_eq!(
            validate("this_is_too_long", "pw", &lookup),
            login::RESPONSE_LOGIN_SERVER_REJECTED_SESSION
        );
    }

    #[test]
    fn validate_succeeds_for_nonexistent_account() {
        let lookup = TestLookup {
            exists: false,
            hash: None,
        };
        assert_eq!(validate("new", "pw", &lookup), login::RESPONSE_SUCCESS);
    }

    #[test]
    fn validate_checks_bcrypt_hash() {
        let hash = bcrypt::hash("pw", bcrypt::DEFAULT_COST).unwrap();
        let lookup = TestLookup {
            exists: true,
            hash: Some(hash),
        };
        assert_eq!(validate("alice", "pw", &lookup), login::RESPONSE_SUCCESS);
        assert_eq!(
            validate("alice", "wrong", &lookup),
            login::RESPONSE_INVALID_CREDENTIALS
        );
    }
}
