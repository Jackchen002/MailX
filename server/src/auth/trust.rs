//! Browser recognition only affects the lifetime of a verified OIDC login.
use super::sessions::LoginSource;
use super::{AuthError, AuthStore, CreatedSession, ValidatedSession, database_error, sha256_hex};
use chrono::Utc;
use rusqlite::{Transaction, params};
use uuid::Uuid;

pub(crate) const MAX_AGE: i64 = 90 * 86_400;

pub(crate) struct BrowserLogin {
    pub previous: Option<String>,
    pub next: Option<String>,
}

impl BrowserLogin {
    // Consume and rotate in the login transaction. An opted-out login forgets
    // the old browser without creating a new record.
    pub(super) fn consume(&self, tx: &Transaction<'_>, now: i64) -> Result<bool, AuthError> {
        tx.execute(
            "DELETE FROM web_browser_trust WHERE last_login <= ?1",
            [now - MAX_AGE],
        )
        .map_err(database_error)?;
        let Some(previous) = &self.previous else {
            return Ok(false);
        };
        let removed = tx
            .execute(
                "DELETE FROM web_browser_trust WHERE token_hash = ?1",
                [sha256_hex(previous)],
            )
            .map_err(database_error)?;
        Ok(self.next.is_some() && removed == 1)
    }

    pub(super) fn remember(
        &self,
        tx: &Transaction<'_>,
        now: i64,
        source: &LoginSource,
        session: &CreatedSession,
    ) -> Result<(), AuthError> {
        let Some(next) = &self.next else {
            return Ok(());
        };
        tx.execute(
            "INSERT INTO web_browser_trust(token_hash, public_id, session_hash, browser, os, last_login)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![sha256_hex(next), Uuid::new_v4().to_string(), sha256_hex(&session.cookie_value),
                source.browser, source.os, now],
        )
        .map_err(database_error)?;
        Ok(())
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrustedBrowser {
    id: String,
    browser: String,
    os: String,
    last_login: i64,
    current: bool,
}

impl AuthStore {
    pub(crate) fn trusted_browsers(
        &self,
        session: &ValidatedSession,
    ) -> Result<Vec<TrustedBrowser>, AuthError> {
        let conn = self.lock_conn()?;
        let now = Utc::now().timestamp();
        session.require_current(&conn, now)?;
        let mut stmt = conn
            .prepare(
                "SELECT public_id, browser, os, last_login, session_hash = ?1
                 FROM web_browser_trust WHERE last_login > ?2 ORDER BY last_login DESC",
            )
            .map_err(database_error)?;
        stmt.query_map(params![session.session_hash, now - MAX_AGE], |row| {
            Ok(TrustedBrowser {
                id: row.get(0)?,
                browser: row.get(1)?,
                os: row.get(2)?,
                last_login: row.get(3)?,
                current: row.get(4)?,
            })
        })
        .map_err(database_error)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database_error)
    }

    pub(crate) fn forget_browser(
        &self,
        session: &ValidatedSession,
        id: &str,
    ) -> Result<(), AuthError> {
        let conn = self.lock_conn()?;
        session.require_current(&conn, Utc::now().timestamp())?;
        conn.execute("DELETE FROM web_browser_trust WHERE public_id = ?1", [id])
            .map_err(database_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oidc_only_browser_lifetime_rotation_expiry_and_opt_out() {
        let dir = crate::test_support::instance_dir();
        let store = AuthStore::open(dir.path()).unwrap();
        store.test_owner();
        store
            .lock_conn()
            .unwrap()
            .execute(
                "INSERT INTO oidc_binding(id,issuer,subject,client_id,provider_name,scopes)
             VALUES (1,'https://issuer.example','owner','web','OIDC','openid')",
                [],
            )
            .unwrap();
        let login = |previous: Option<&str>, next: Option<&str>, days: bool| {
            let browser = BrowserLogin {
                previous: previous.map(str::to_owned),
                next: next.map(str::to_owned),
            };
            let created = store
                .login_oidc(
                    "https://issuer.example",
                    "owner",
                    0,
                    &LoginSource::default(),
                    Some(&browser),
                    None,
                )
                .unwrap();
            let ttl: i64 = store
                .lock_conn()
                .unwrap()
                .query_row(
                    "SELECT expires_at-created_at FROM sessions WHERE session_hash=?1",
                    [sha256_hex(&created.cookie_value)],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(ttl, if days { 30 * 86_400 } else { 12 * 3600 });
            created.validated()
        };
        login(None, Some("first"), false);
        let active = login(Some("first"), Some("second"), true);
        login(Some("first"), None, false);
        let browsers = store.trusted_browsers(&active).unwrap();
        assert_eq!(browsers.len(), 1);
        assert!(browsers[0].current);
        store.forget_browser(&active, &browsers[0].id).unwrap();
        login(Some("second"), Some("third"), false);
        store
            .lock_conn()
            .unwrap()
            .execute(
                "UPDATE web_browser_trust SET last_login=unixepoch()-?1",
                [MAX_AGE],
            )
            .unwrap();
        login(Some("third"), Some("fourth"), false);
        login(Some("fourth"), None, false);
        assert!(store.trusted_browsers(&active).unwrap().is_empty());
    }
}
