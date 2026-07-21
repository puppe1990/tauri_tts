use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use uuid::Uuid;

use super::schema::migrate;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VoiceRecord {
    pub id: i64,
    pub voice_id: String,
    pub name: String,
    pub category: Option<String>,
    pub labels: JsonValue,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct NewVoice {
    pub voice_id: String,
    pub name: String,
    pub category: Option<String>,
    pub labels: JsonValue,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationRecord {
    pub id: i64,
    pub text: String,
    pub voice_id: String,
    pub model_id: String,
    pub output_format: String,
    pub language_code: Option<String>,
    pub quality_preset: Option<String>,
    pub stability: Option<f64>,
    pub similarity_boost: Option<f64>,
    pub style: Option<f64>,
    pub speaker_boost: Option<bool>,
    pub audio_path: String,
    pub audio_binary: Option<Vec<u8>>,
    pub character_count: i64,
    pub content_type: String,
    pub request_id: Option<String>,
    pub remote_history_item_id: Option<String>,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Listing row without loading the full audio blob.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationSummary {
    pub id: i64,
    pub text: String,
    pub voice_id: String,
    pub model_id: String,
    pub output_format: String,
    pub language_code: Option<String>,
    pub quality_preset: Option<String>,
    pub stability: Option<f64>,
    pub similarity_boost: Option<f64>,
    pub style: Option<f64>,
    pub speaker_boost: Option<bool>,
    pub audio_path: String,
    pub character_count: i64,
    pub content_type: String,
    pub request_id: Option<String>,
    pub remote_history_item_id: Option<String>,
    pub has_audio: bool,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct NewGeneration {
    pub text: String,
    pub voice_id: String,
    pub model_id: String,
    pub output_format: String,
    pub language_code: Option<String>,
    pub quality_preset: Option<String>,
    pub stability: Option<f64>,
    pub similarity_boost: Option<f64>,
    pub style: Option<f64>,
    pub speaker_boost: Option<bool>,
    pub audio_path: Option<String>,
    pub audio_binary: Option<Vec<u8>>,
    pub character_count: i64,
    pub content_type: String,
    pub request_id: Option<String>,
    pub remote_history_item_id: Option<String>,
}

pub struct Repository {
    conn: Connection,
}

impl Repository {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn upsert_voice(&self, voice: &NewVoice) -> Result<VoiceRecord> {
        let now = Utc::now().to_rfc3339();
        let labels_json = serde_json::to_string(&voice.labels).unwrap_or_else(|_| "{}".into());

        self.conn.execute(
            r#"
            INSERT INTO audio_voices (voice_id, name, category, labels_json, inserted_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?5)
            ON CONFLICT(voice_id) DO UPDATE SET
                name = excluded.name,
                category = excluded.category,
                labels_json = excluded.labels_json,
                updated_at = excluded.updated_at
            "#,
            params![
                voice.voice_id,
                voice.name,
                voice.category,
                labels_json,
                now
            ],
        )?;

        self.get_voice_by_voice_id(&voice.voice_id)?
            .ok_or_else(|| rusqlite::Error::QueryReturnedNoRows)
    }

    pub fn list_voices(&self) -> Result<Vec<VoiceRecord>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, voice_id, name, category, labels_json, inserted_at, updated_at
            FROM audio_voices
            ORDER BY name ASC, voice_id ASC
            "#,
        )?;
        let rows = stmt.query_map([], map_voice_row)?;
        rows.collect()
    }

    pub fn get_voice_by_voice_id(&self, voice_id: &str) -> Result<Option<VoiceRecord>> {
        self.conn
            .query_row(
                r#"
                SELECT id, voice_id, name, category, labels_json, inserted_at, updated_at
                FROM audio_voices WHERE voice_id = ?1
                "#,
                params![voice_id],
                map_voice_row,
            )
            .optional()
    }

    pub fn insert_generation(&self, gen: &NewGeneration) -> Result<GenerationRecord> {
        let now = Utc::now().to_rfc3339();
        let audio_path = gen.audio_path.clone().unwrap_or_else(|| {
            format!("embedded://{}.mp3", Uuid::new_v4())
        });

        if gen.audio_binary.is_none() && gen.audio_path.as_ref().map(|p| p.is_empty()).unwrap_or(true) {
            // still allow path-only if audio_path was provided
            if gen.audio_path.is_none() {
                return Err(rusqlite::Error::InvalidParameterName(
                    "audio_binary or audio_path required".into(),
                ));
            }
        }

        self.conn.execute(
            r#"
            INSERT INTO audio_generations (
                text, voice_id, model_id, output_format, language_code,
                quality_preset, stability, similarity_boost, style, speaker_boost,
                audio_path, audio_binary, character_count, content_type,
                request_id, remote_history_item_id, inserted_at, updated_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9, ?10,
                ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?17
            )
            "#,
            params![
                gen.text,
                gen.voice_id,
                gen.model_id,
                gen.output_format,
                gen.language_code,
                gen.quality_preset,
                gen.stability,
                gen.similarity_boost,
                gen.style,
                gen.speaker_boost.map(|b| if b { 1 } else { 0 }),
                audio_path,
                gen.audio_binary,
                gen.character_count,
                gen.content_type,
                gen.request_id,
                gen.remote_history_item_id,
                now,
            ],
        )?;

        let id = self.conn.last_insert_rowid();
        self.get_generation(id)?
            .ok_or_else(|| rusqlite::Error::QueryReturnedNoRows)
    }

    pub fn list_generations(&self) -> Result<Vec<GenerationSummary>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT
                id, text, voice_id, model_id, output_format, language_code,
                quality_preset, stability, similarity_boost, style, speaker_boost,
                audio_path, character_count, content_type, request_id, remote_history_item_id,
                (audio_binary IS NOT NULL) AS has_audio,
                inserted_at, updated_at
            FROM audio_generations
            ORDER BY inserted_at DESC, id DESC
            "#,
        )?;
        let rows = stmt.query_map([], map_summary_row)?;
        rows.collect()
    }

    pub fn get_generation(&self, id: i64) -> Result<Option<GenerationRecord>> {
        self.conn
            .query_row(
                r#"
                SELECT
                    id, text, voice_id, model_id, output_format, language_code,
                    quality_preset, stability, similarity_boost, style, speaker_boost,
                    audio_path, audio_binary, character_count, content_type,
                    request_id, remote_history_item_id, inserted_at, updated_at
                FROM audio_generations WHERE id = ?1
                "#,
                params![id],
                map_generation_row,
            )
            .optional()
    }
}

fn parse_dt(s: String) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(&s)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn map_voice_row(row: &rusqlite::Row<'_>) -> Result<VoiceRecord> {
    let labels_json: String = row.get(4)?;
    let labels: JsonValue = serde_json::from_str(&labels_json).unwrap_or(JsonValue::Object(Default::default()));
    Ok(VoiceRecord {
        id: row.get(0)?,
        voice_id: row.get(1)?,
        name: row.get(2)?,
        category: row.get(3)?,
        labels,
        inserted_at: parse_dt(row.get(5)?),
        updated_at: parse_dt(row.get(6)?),
    })
}

fn map_summary_row(row: &rusqlite::Row<'_>) -> Result<GenerationSummary> {
    let speaker: Option<i64> = row.get(10)?;
    Ok(GenerationSummary {
        id: row.get(0)?,
        text: row.get(1)?,
        voice_id: row.get(2)?,
        model_id: row.get(3)?,
        output_format: row.get(4)?,
        language_code: row.get(5)?,
        quality_preset: row.get(6)?,
        stability: row.get(7)?,
        similarity_boost: row.get(8)?,
        style: row.get(9)?,
        speaker_boost: speaker.map(|v| v != 0),
        audio_path: row.get(11)?,
        character_count: row.get(12)?,
        content_type: row.get(13)?,
        request_id: row.get(14)?,
        remote_history_item_id: row.get(15)?,
        has_audio: row.get::<_, i64>(16)? != 0,
        inserted_at: parse_dt(row.get(17)?),
        updated_at: parse_dt(row.get(18)?),
    })
}

fn map_generation_row(row: &rusqlite::Row<'_>) -> Result<GenerationRecord> {
    let speaker: Option<i64> = row.get(10)?;
    Ok(GenerationRecord {
        id: row.get(0)?,
        text: row.get(1)?,
        voice_id: row.get(2)?,
        model_id: row.get(3)?,
        output_format: row.get(4)?,
        language_code: row.get(5)?,
        quality_preset: row.get(6)?,
        stability: row.get(7)?,
        similarity_boost: row.get(8)?,
        style: row.get(9)?,
        speaker_boost: speaker.map(|v| v != 0),
        audio_path: row.get(11)?,
        audio_binary: row.get(12)?,
        character_count: row.get(13)?,
        content_type: row.get(14)?,
        request_id: row.get(15)?,
        remote_history_item_id: row.get(16)?,
        inserted_at: parse_dt(row.get(17)?),
        updated_at: parse_dt(row.get(18)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::NamedTempFile;

    fn sample_voice() -> NewVoice {
        NewVoice {
            voice_id: "voice_1".into(),
            name: "Rachel".into(),
            category: Some("premade".into()),
            labels: json!({"accent": "american"}),
        }
    }

    fn sample_generation(audio: Vec<u8>) -> NewGeneration {
        NewGeneration {
            text: "Olá, este é um texto de teste para TTS.".into(),
            voice_id: "voice_1".into(),
            model_id: "eleven_multilingual_v2".into(),
            output_format: "mp3_44100_128".into(),
            language_code: Some("pt".into()),
            quality_preset: Some("high".into()),
            stability: Some(0.35),
            similarity_boost: Some(0.9),
            style: Some(0.15),
            speaker_boost: Some(true),
            audio_path: None,
            audio_binary: Some(audio),
            character_count: 40,
            content_type: "audio/mpeg".into(),
            request_id: Some("req-1".into()),
            remote_history_item_id: Some("hist-1".into()),
        }
    }

    #[test]
    fn voice_upsert_and_list_round_trip() {
        let repo = Repository::open_in_memory().unwrap();
        let saved = repo.upsert_voice(&sample_voice()).unwrap();
        assert_eq!(saved.voice_id, "voice_1");
        assert_eq!(saved.name, "Rachel");
        assert_eq!(saved.labels["accent"], "american");

        let updated = repo
            .upsert_voice(&NewVoice {
                voice_id: "voice_1".into(),
                name: "Rachel Updated".into(),
                category: Some("premade".into()),
                labels: json!({}),
            })
            .unwrap();
        assert_eq!(updated.name, "Rachel Updated");
        assert_eq!(updated.id, saved.id);

        let listed = repo.list_voices().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Rachel Updated");
    }

    #[test]
    fn generation_insert_list_get_round_trip_with_audio_bytes() {
        let repo = Repository::open_in_memory().unwrap();
        let audio = b"ID3fake-mp3-bytes".to_vec();
        let inserted = repo.insert_generation(&sample_generation(audio.clone())).unwrap();

        assert!(inserted.id > 0);
        assert_eq!(inserted.audio_binary.as_ref().unwrap(), &audio);
        assert!(inserted.audio_path.starts_with("embedded://"));
        assert_eq!(inserted.character_count, 40);
        assert_eq!(inserted.quality_preset.as_deref(), Some("high"));
        assert_eq!(inserted.voice_id, "voice_1");

        let list = repo.list_generations().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, inserted.id);
        assert!(list[0].has_audio);
        assert_eq!(list[0].text, inserted.text);
        // listing must not require loading binary in summary path
        assert_eq!(list[0].model_id, "eleven_multilingual_v2");

        let fetched = repo.get_generation(inserted.id).unwrap().expect("found");
        assert_eq!(fetched.audio_binary.unwrap(), audio);
        assert_eq!(fetched.request_id.as_deref(), Some("req-1"));
        assert_eq!(fetched.remote_history_item_id.as_deref(), Some("hist-1"));
        assert_eq!(fetched.speaker_boost, Some(true));
    }

    #[test]
    fn repository_persists_to_temp_file_across_reopen() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap();

        {
            let repo = Repository::open(path).unwrap();
            repo.upsert_voice(&sample_voice()).unwrap();
            repo.insert_generation(&sample_generation(b"bytes".to_vec()))
                .unwrap();
        }

        let repo = Repository::open(path).unwrap();
        assert_eq!(repo.list_voices().unwrap().len(), 1);
        let gens = repo.list_generations().unwrap();
        assert_eq!(gens.len(), 1);
        assert_eq!(gens[0].text, "Olá, este é um texto de teste para TTS.");
        let full = repo.get_generation(gens[0].id).unwrap().unwrap();
        assert_eq!(full.audio_binary.unwrap(), b"bytes");
    }
}
