use rusqlite::{Connection, Result};

/// Create audio_voices and audio_generations tables (Phoenix-equivalent fields).
pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS audio_voices (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            voice_id TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            category TEXT,
            labels_json TEXT NOT NULL DEFAULT '{}',
            inserted_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_audio_voices_name ON audio_voices(name);

        CREATE TABLE IF NOT EXISTS audio_generations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            voice_id TEXT NOT NULL,
            model_id TEXT NOT NULL,
            output_format TEXT NOT NULL DEFAULT 'mp3_44100_128',
            language_code TEXT,
            quality_preset TEXT,
            stability REAL,
            similarity_boost REAL,
            style REAL,
            speaker_boost INTEGER,
            audio_path TEXT NOT NULL,
            audio_binary BLOB,
            character_count INTEGER NOT NULL,
            content_type TEXT NOT NULL,
            request_id TEXT,
            remote_history_item_id TEXT,
            inserted_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_audio_generations_inserted_at
            ON audio_generations(inserted_at);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_audio_generations_request_id
            ON audio_generations(request_id)
            WHERE request_id IS NOT NULL;
        "#,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn migrate_creates_expected_tables() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();

        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name IN ('audio_voices','audio_generations') ORDER BY name",
            )
            .unwrap();
        let names: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(names, vec!["audio_generations", "audio_voices"]);
    }
}
