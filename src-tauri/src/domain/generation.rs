use serde::{Deserialize, Serialize};

use super::quality::{default_quality_preset, default_voice_settings, voice_settings_for, VoiceSettings};

pub const QUALITY_PRESETS: &[&str] = &["high", "balanced", "consistent"];
pub const MIN_TEXT_LEN: usize = 10;
pub const MAX_TEXT_LEN: usize = 10_000;
pub const DEFAULT_OUTPUT_FORMAT: &str = "mp3_44100_128";
pub const DEFAULT_LANGUAGE_CODE: &str = "pt";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationInput {
    pub text: String,
    pub voice_id: String,
    pub model_id: String,
    pub output_format: Option<String>,
    pub language_code: Option<String>,
    pub quality_preset: Option<String>,
    pub stability: Option<f64>,
    pub similarity_boost: Option<f64>,
    pub style: Option<f64>,
    pub speaker_boost: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidatedGeneration {
    pub text: String,
    pub voice_id: String,
    pub model_id: String,
    pub output_format: String,
    pub language_code: Option<String>,
    pub quality_preset: String,
    pub voice_settings: VoiceSettings,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GenerationValidationError {
    #[error("text is required")]
    TextRequired,
    #[error("text must be at least {MIN_TEXT_LEN} characters")]
    TextTooShort,
    #[error("text must be at most {MAX_TEXT_LEN} characters")]
    TextTooLong,
    #[error("voice_id is required")]
    VoiceIdRequired,
    #[error("voice_id must be at least 2 characters")]
    VoiceIdTooShort,
    #[error("model_id is required")]
    ModelIdRequired,
    #[error("model_id must be at least 2 characters")]
    ModelIdTooShort,
    #[error("output_format must be at least 3 characters")]
    OutputFormatInvalid,
    #[error("quality_preset must be one of: high, balanced, consistent")]
    QualityPresetInvalid,
    #[error("stability must be between 0.0 and 1.0")]
    StabilityOutOfRange,
    #[error("similarity_boost must be between 0.0 and 1.0")]
    SimilarityBoostOutOfRange,
    #[error("style must be between 0.0 and 1.0")]
    StyleOutOfRange,
}

fn in_unit_interval(value: f64) -> bool {
    (0.0..=1.0).contains(&value)
}

/// Prepare text the same way as the Phoenix studio before synthesis.
pub fn prepare_text_for_synthesis(text: &str) -> String {
    let mut out = text.replace("\r\n", "\n");
    for ch in ['\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}'] {
        out = out.replace(ch, "");
    }
    // Collapse horizontal whitespace
    let mut collapsed = String::with_capacity(out.len());
    let mut prev_space = false;
    for ch in out.chars() {
        if ch == ' ' || ch == '\t' {
            if !prev_space {
                collapsed.push(' ');
                prev_space = true;
            }
        } else if ch == '\n' {
            // trim spaces around newlines later
            collapsed.push('\n');
            prev_space = false;
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }
    // Normalize spaces around newlines
    let re_newlines: String = collapsed
        .lines()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join("\n");
    // Collapse 3+ newlines to 2
    let mut normalized = String::new();
    let mut newline_run = 0;
    for ch in re_newlines.chars() {
        if ch == '\n' {
            newline_run += 1;
            if newline_run <= 2 {
                normalized.push('\n');
            }
        } else {
            newline_run = 0;
            normalized.push(ch);
        }
    }
    normalized.trim().to_string()
}

pub fn validate_generation_input(
    input: GenerationInput,
) -> Result<ValidatedGeneration, GenerationValidationError> {
    let text = prepare_text_for_synthesis(&input.text);
    if text.is_empty() {
        return Err(GenerationValidationError::TextRequired);
    }
    let text_len = text.chars().count();
    if text_len < MIN_TEXT_LEN {
        return Err(GenerationValidationError::TextTooShort);
    }
    if text_len > MAX_TEXT_LEN {
        return Err(GenerationValidationError::TextTooLong);
    }

    let voice_id = input.voice_id.trim().to_string();
    if voice_id.is_empty() {
        return Err(GenerationValidationError::VoiceIdRequired);
    }
    if voice_id.chars().count() < 2 {
        return Err(GenerationValidationError::VoiceIdTooShort);
    }

    let model_id = input.model_id.trim().to_string();
    if model_id.is_empty() {
        return Err(GenerationValidationError::ModelIdRequired);
    }
    if model_id.chars().count() < 2 {
        return Err(GenerationValidationError::ModelIdTooShort);
    }

    let output_format = input
        .output_format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_OUTPUT_FORMAT)
        .to_string();
    if output_format.chars().count() < 3 {
        return Err(GenerationValidationError::OutputFormatInvalid);
    }

    let quality_preset = input
        .quality_preset
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_quality_preset())
        .to_string();
    if !QUALITY_PRESETS.contains(&quality_preset.as_str()) {
        return Err(GenerationValidationError::QualityPresetInvalid);
    }

    if let Some(v) = input.stability {
        if !in_unit_interval(v) {
            return Err(GenerationValidationError::StabilityOutOfRange);
        }
    }
    if let Some(v) = input.similarity_boost {
        if !in_unit_interval(v) {
            return Err(GenerationValidationError::SimilarityBoostOutOfRange);
        }
    }
    if let Some(v) = input.style {
        if !in_unit_interval(v) {
            return Err(GenerationValidationError::StyleOutOfRange);
        }
    }

    let language_code = input
        .language_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    let voice_settings = voice_settings_for(
        Some(&quality_preset),
        input.stability,
        input.similarity_boost,
        input.style,
        input.speaker_boost,
    );

    Ok(ValidatedGeneration {
        text,
        voice_id,
        model_id,
        output_format,
        language_code,
        quality_preset,
        voice_settings,
    })
}

pub fn default_generation_form() -> GenerationInput {
    let defaults = default_voice_settings();
    GenerationInput {
        text: String::new(),
        voice_id: String::new(),
        model_id: String::new(),
        output_format: Some(DEFAULT_OUTPUT_FORMAT.to_string()),
        language_code: Some(DEFAULT_LANGUAGE_CODE.to_string()),
        quality_preset: Some(default_quality_preset().to_string()),
        stability: Some(defaults.stability),
        similarity_boost: Some(defaults.similarity_boost),
        style: Some(defaults.style),
        speaker_boost: Some(defaults.use_speaker_boost),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_input() -> GenerationInput {
        GenerationInput {
            text: "Olá, este é um texto de teste para TTS.".to_string(),
            voice_id: "voice_abc".to_string(),
            model_id: "eleven_multilingual_v2".to_string(),
            output_format: Some("mp3_44100_128".to_string()),
            language_code: Some("pt".to_string()),
            quality_preset: Some("high".to_string()),
            stability: Some(0.35),
            similarity_boost: Some(0.9),
            style: Some(0.15),
            speaker_boost: Some(true),
        }
    }

    #[test]
    fn accepts_valid_generation_input() {
        let result = validate_generation_input(valid_input()).expect("should be valid");
        assert_eq!(result.voice_id, "voice_abc");
        assert_eq!(result.quality_preset, "high");
        assert!((result.voice_settings.stability - 0.35).abs() < f64::EPSILON);
    }

    #[test]
    fn rejects_text_shorter_than_ten_chars() {
        let mut input = valid_input();
        input.text = "short".to_string();
        let err = validate_generation_input(input).unwrap_err();
        assert_eq!(err, GenerationValidationError::TextTooShort);
    }

    #[test]
    fn rejects_empty_voice_id() {
        let mut input = valid_input();
        input.voice_id = "  ".to_string();
        let err = validate_generation_input(input).unwrap_err();
        assert_eq!(err, GenerationValidationError::VoiceIdRequired);
    }

    #[test]
    fn rejects_invalid_quality_preset() {
        let mut input = valid_input();
        input.quality_preset = Some("ultra".to_string());
        let err = validate_generation_input(input).unwrap_err();
        assert_eq!(err, GenerationValidationError::QualityPresetInvalid);
    }

    #[test]
    fn rejects_stability_out_of_range() {
        let mut input = valid_input();
        input.stability = Some(1.5);
        let err = validate_generation_input(input).unwrap_err();
        assert_eq!(err, GenerationValidationError::StabilityOutOfRange);
    }

    #[test]
    fn applies_default_output_format_when_missing() {
        let mut input = valid_input();
        input.output_format = None;
        let result = validate_generation_input(input).unwrap();
        assert_eq!(result.output_format, DEFAULT_OUTPUT_FORMAT);
    }

    #[test]
    fn prepare_text_trims_and_collapses_whitespace() {
        let prepared = prepare_text_for_synthesis("  Hello   world  \n\n\n  next  ");
        assert_eq!(prepared, "Hello world\n\nnext");
    }
}
