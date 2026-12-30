//! Persistent credentials for the CLI and HTTP server. Only digests reach Turso.
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use turso::{Builder, Connection, Database};

pub const SESSION_SECONDS: i64 = 12 * 60 * 60;
pub(crate) const REMEMBERED_SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;

pub struct AuthStore(Database);

fn secret() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)?;
    Ok(hex::encode(bytes))
}

fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value))
}

impl AuthStore {
    pub async fn open(path: &str) -> Result<Self> {
        ensure!(
            !path.is_empty() && path != ":memory:",
            "provide a persistent --auth-db path"
        );
        // Allow the CLI and server to share the database on the same machine.
        let db = Builder::new_local(path)
            .experimental_multiprocess_wal(cfg!(all(unix, target_pointer_width = "64")))
            .build()
            .await
            .with_context(|| format!("opening auth database {path}"))?;
        let store = Self(db);
        let schema = "CREATE TABLE IF NOT EXISTS tokens (
                digest TEXT PRIMARY KEY, id TEXT UNIQUE NOT NULL, name TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
                digest TEXT PRIMARY KEY, token_digest TEXT NOT NULL, expires INTEGER NOT NULL
            );";
        store.connect()?.execute_batch(schema).await?;
        Ok(store)
    }

    fn connect(&self) -> Result<Connection> {
        let conn = self.0.connect()?;
        conn.busy_timeout(Duration::from_secs(3))?;
        Ok(conn)
    }

    pub async fn generate(&self, name: &str) -> Result<(String, String)> {
        let token = format!("mdict_{}", secret()?);
        let hash = digest(&token);
        let id = &hash[..16];
        self.connect()?
            .execute(
                "INSERT INTO tokens (digest, id, name) VALUES (?1, ?2, ?3)",
                (hash.as_str(), id, name),
            )
            .await?;
        Ok((id.to_owned(), token))
    }

    pub async fn list(&self) -> Result<Vec<(String, String)>> {
        let mut rows = self
            .connect()?
            .query("SELECT id, name FROM tokens ORDER BY rowid", ())
            .await?;
        let mut tokens = Vec::new();
        while let Some(row) = rows.next().await? {
            tokens.push((row.get(0)?, row.get(1)?));
        }
        Ok(tokens)
    }

    pub async fn revoke(&self, id: &str) -> Result<()> {
        let n = self
            .connect()?
            .execute("DELETE FROM tokens WHERE id = ?1", [id])
            .await?;
        ensure!(n == 1, "unknown token ID");
        Ok(())
    }

    pub async fn valid_token(&self, token: &str) -> Result<bool> {
        let mut rows = self
            .connect()?
            .query("SELECT 1 FROM tokens WHERE digest = ?1", [digest(token)])
            .await?;
        Ok(rows.next().await?.is_some())
    }

    pub async fn start_session(&self, token: &str) -> Result<Option<String>> {
        self.start_session_for(token, SESSION_SECONDS).await
    }

    pub(crate) async fn start_session_for(
        &self,
        token: &str,
        lifetime: i64,
    ) -> Result<Option<String>> {
        if !self.valid_token(token).await? {
            return Ok(None);
        }
        let session = secret()?;
        let conn = self.connect()?;
        conn.execute(
            "DELETE FROM sessions WHERE expires <= unixepoch()
             OR token_digest NOT IN (SELECT digest FROM tokens)",
            (),
        )
        .await?;
        conn.execute(
            "INSERT INTO sessions (digest, token_digest, expires)
             VALUES (?1, ?2, unixepoch() + ?3)",
            (digest(&session), digest(token), lifetime),
        )
        .await?;
        Ok(Some(session))
    }

    pub async fn valid_session(&self, session: &str) -> Result<bool> {
        // Joining on every request also invalidates sessions on token revocation.
        let mut rows = self
            .connect()?
            .query(
                "SELECT 1 FROM sessions s JOIN tokens t ON s.token_digest = t.digest
                 WHERE s.digest = ?1 AND s.expires > unixepoch()",
                [digest(session)],
            )
            .await?;
        Ok(rows.next().await?.is_some())
    }

    pub async fn end_session(&self, session: &str) -> Result<bool> {
        let removed = self
            .connect()?
            .execute(
                "DELETE FROM sessions WHERE digest = ?1 AND expires > unixepoch()
             AND token_digest IN (SELECT digest FROM tokens)",
                [digest(session)],
            )
            .await?;
        Ok(removed == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn remembered_session_survives_restart_and_expires_after_thirty_days() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("auth.db");
        let store = AuthStore::open(path.to_str().unwrap()).await?;
        let (_, token) = store.generate("test").await?;
        let short = store.start_session(&token).await?.unwrap();
        let remembered = store
            .start_session_for(&token, REMEMBERED_SESSION_SECONDS)
            .await?
            .unwrap();
        drop(store);

        let store = AuthStore::open(path.to_str().unwrap()).await?;
        let conn = store.connect()?;
        // Age both sessions without changing the system clock.
        conn.execute("UPDATE sessions SET expires = expires - 12 * 3600", ())
            .await?;
        assert!(!store.valid_session(&short).await?);
        assert!(store.valid_session(&remembered).await?);
        conn.execute("UPDATE sessions SET expires = expires - 29 * 86400", ())
            .await?;
        assert!(store.valid_session(&remembered).await?);
        conn.execute("UPDATE sessions SET expires = expires - 12 * 3600", ())
            .await?;
        assert!(!store.valid_session(&remembered).await?);
        Ok(())
    }

    #[tokio::test]
    async fn stored_credentials_are_digests_and_expiry_is_enforced() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = AuthStore::open(dir.path().join("auth.db").to_str().unwrap()).await?;
        let (_, token) = store.generate("test").await?;
        let session = store.start_session(&token).await?.unwrap();
        let conn = store.connect()?;
        let mut rows = conn.query(
            "SELECT t.digest, s.digest FROM tokens t JOIN sessions s ON s.token_digest = t.digest",
            (),
        ).await?;
        let row = rows.next().await?.unwrap();
        assert_eq!(row.get::<String>(0)?, digest(&token));
        assert_eq!(row.get::<String>(1)?, digest(&session));
        drop(rows);
        assert!(!store.valid_token(&digest(&token)).await?);
        assert!(store.valid_session(&session).await?);
        conn.execute("UPDATE sessions SET expires = unixepoch()", ())
            .await?;
        assert!(!store.valid_session(&session).await?);
        assert!(store.valid_token(&token).await?);
        Ok(())
    }
}
