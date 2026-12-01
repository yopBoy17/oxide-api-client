use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use crate::model::{
    CollectionItem, HistoryItem, HttpMethod, RequestSpec, ResponseSnapshot, SavedRequestItem,
    StoredRequestData,
};

const HISTORY_LIMIT: usize = 100;

pub fn database_path() -> Result<PathBuf, String> {
    let base = if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|path| path.join("Library/Application Support/Oxide Client"))
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|path| path.join("Oxide Client"))
    } else if let Some(path) = std::env::var_os("XDG_DATA_HOME") {
        Some(PathBuf::from(path).join("oxide-client"))
    } else {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|path| path.join(".local/share/oxide-client"))
    }
    .ok_or("Cannot determine the application data directory")?;

    std::fs::create_dir_all(&base)
        .map_err(|error| format!("Cannot create application data directory: {error}"))?;
    Ok(database_file(&base))
}

fn database_file(base: &Path) -> PathBuf {
    base.join("oxide.db")
}

fn connection() -> Result<Connection, String> {
    let connection = Connection::open(database_path()?)
        .map_err(|error| format!("Cannot open local database: {error}"))?;
    connection
        .execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS history (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 method TEXT NOT NULL,
                 url TEXT NOT NULL,
                 status INTEGER,
                 elapsed_ms INTEGER,
                 size_bytes INTEGER,
                 created_at TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE INDEX IF NOT EXISTS idx_history_created_at
                 ON history(created_at DESC);
             CREATE TABLE IF NOT EXISTS collections (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 created_at TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE IF NOT EXISTS saved_requests (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 collection_id INTEGER NOT NULL,
                 name TEXT NOT NULL,
                 method TEXT NOT NULL,
                 url TEXT NOT NULL,
                 payload_json TEXT NOT NULL,
                 created_at TEXT NOT NULL DEFAULT (datetime('now')),
                 FOREIGN KEY (collection_id) REFERENCES collections(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS idx_saved_requests_collection
                 ON saved_requests(collection_id, id);",
        )
        .map_err(|error| format!("Cannot initialize local database: {error}"))?;
    Ok(connection)
}

pub fn save_history(
    request: &RequestSpec,
    response: Option<&ResponseSnapshot>,
) -> Result<(), String> {
    let connection = connection()?;
    let (status, elapsed_ms, size_bytes) = response
        .map(|response| {
            (
                Some(i64::from(response.status)),
                Some(response.elapsed_ms.min(i64::MAX as u128) as i64),
                Some(response.size_bytes.min(i64::MAX as usize) as i64),
            )
        })
        .unwrap_or((None, None, None));

    connection
        .execute(
            "INSERT INTO history (method, url, status, elapsed_ms, size_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                request.method.to_string(),
                request.url,
                status,
                elapsed_ms,
                size_bytes
            ],
        )
        .map_err(|error| format!("Cannot save request history: {error}"))?;

    connection
        .execute(
            "DELETE FROM history
             WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            params![HISTORY_LIMIT as i64],
        )
        .map_err(|error| format!("Cannot trim request history: {error}"))?;
    Ok(())
}

pub fn load_history() -> Result<Vec<HistoryItem>, String> {
    let connection = connection()?;
    let mut statement = connection
        .prepare(
            "SELECT id, method, url, status, elapsed_ms, created_at
             FROM history
             ORDER BY id DESC
             LIMIT ?1",
        )
        .map_err(|error| format!("Cannot prepare history query: {error}"))?;

    let rows = statement
        .query_map(params![HISTORY_LIMIT as i64], |row| {
            let elapsed: Option<i64> = row.get(4)?;
            Ok(HistoryItem {
                id: row.get(0)?,
                method: row.get(1)?,
                url: row.get(2)?,
                status: row.get::<_, Option<i64>>(3)?.map(|value| value as u16),
                elapsed_ms: elapsed.map(|value| value.max(0) as u128),
                created_at: row.get(5)?,
            })
        })
        .map_err(|error| format!("Cannot read request history: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Cannot decode request history: {error}"))
}

pub fn clear_history() -> Result<(), String> {
    connection()?
        .execute("DELETE FROM history", [])
        .map_err(|error| format!("Cannot clear request history: {error}"))?;
    Ok(())
}

pub fn create_collection(name: &str) -> Result<i64, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Введите название коллекции".into());
    }

    let connection = connection()?;
    connection
        .execute("INSERT INTO collections (name) VALUES (?1)", params![name])
        .map_err(|error| format!("Cannot create collection: {error}"))?;
    Ok(connection.last_insert_rowid())
}

pub fn save_collection_request(
    collection_id: i64,
    name: &str,
    request: &StoredRequestData,
) -> Result<i64, String> {
    let payload = serde_json::to_string(request)
        .map_err(|error| format!("Cannot encode saved request: {error}"))?;
    let connection = connection()?;
    connection
        .execute(
            "INSERT INTO saved_requests (collection_id, name, method, url, payload_json)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                collection_id,
                name,
                request.method.to_string(),
                request.url,
                payload
            ],
        )
        .map_err(|error| format!("Cannot save request to collection: {error}"))?;
    Ok(connection.last_insert_rowid())
}

pub fn update_collection_request(
    id: i64,
    name: &str,
    request: &StoredRequestData,
) -> Result<(), String> {
    let payload = serde_json::to_string(request)
        .map_err(|error| format!("Cannot encode saved request: {error}"))?;
    let connection = connection()?;
    let updated = connection
        .execute(
            "UPDATE saved_requests
             SET name = ?2, method = ?3, url = ?4, payload_json = ?5
             WHERE id = ?1",
            params![id, name, request.method.to_string(), request.url, payload],
        )
        .map_err(|error| format!("Cannot autosave collection request: {error}"))?;
    if updated == 0 {
        return Err("Saved request no longer exists".into());
    }
    Ok(())
}

pub fn load_collections() -> Result<Vec<CollectionItem>, String> {
    let connection = connection()?;
    let mut collection_statement = connection
        .prepare("SELECT id, name FROM collections ORDER BY id")
        .map_err(|error| format!("Cannot prepare collections query: {error}"))?;
    let collection_rows = collection_statement
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| format!("Cannot read collections: {error}"))?;
    let collections = collection_rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Cannot decode collections: {error}"))?;

    let mut result = Vec::with_capacity(collections.len());
    for (id, name) in collections {
        let mut request_statement = connection
            .prepare(
                "SELECT id, name, method, url
                 FROM saved_requests
                 WHERE collection_id = ?1
                 ORDER BY id",
            )
            .map_err(|error| format!("Cannot prepare saved requests query: {error}"))?;
        let request_rows = request_statement
            .query_map(params![id], |row| {
                let method = row.get::<_, String>(2)?;
                Ok(SavedRequestItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    method: method.parse::<HttpMethod>().unwrap_or_default(),
                    url: row.get(3)?,
                })
            })
            .map_err(|error| format!("Cannot read saved requests: {error}"))?;
        let requests = request_rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Cannot decode saved requests: {error}"))?;
        result.push(CollectionItem { id, name, requests });
    }
    Ok(result)
}

pub fn load_collection_request(id: i64) -> Result<StoredRequestData, String> {
    let connection = connection()?;
    let payload = connection
        .query_row(
            "SELECT payload_json FROM saved_requests WHERE id = ?1",
            params![id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|error| format!("Cannot load saved request: {error}"))?;
    serde_json::from_str(&payload).map_err(|error| format!("Cannot decode saved request: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_file_has_expected_name() {
        assert_eq!(
            database_file(Path::new("application-data"))
                .file_name()
                .unwrap()
                .to_string_lossy(),
            "oxide.db"
        );
    }
}
