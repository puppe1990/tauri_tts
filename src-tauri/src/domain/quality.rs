use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceSettings {
    pub stability: f64,
    pub similarity_boost: f64,
    pub style: f64,
    pub use_speaker_boost: bool,
}

pub fn default_quality_preset() -> &'static str {
    "high"
}

pub fn default_voice_settings() -> VoiceSettings {
    preset_voice_settings("high")
}

pub fn preset_voice_settings(quality_preset: &str) -> VoiceSettings {
    match quality_preset {
        "balanced" => VoiceSettings {
            stability: 0.45,
            similarity_boost: 0.8,
            style: 0.1,
            use_speaker_boost: true,
        },
        "consistent" => VoiceSettings {
            stability: 0.65,
            similarity_boost: 0.78,
            style: 0.0,
            use_speaker_boost: true,
        },
        _ => VoiceSettings {
            stability: 0.35,
            similarity_boost: 0.9,
            style: 0.15,
            use_speaker_boost: true,
        },
    }
}

/// Merge explicit overrides on top of the quality preset defaults.
pub fn voice_settings_for(
    quality_preset: Option<&str>,
    stability: Option<f64>,
    similarity_boost: Option<f64>,
    style: Option<f64>,
    speaker_boost: Option<bool>,
) -> VoiceSettings {
    let mut settings = preset_voice_settings(quality_preset.unwrap_or(default_quality_preset()));
    if let Some(v) = stability {
        settings.stability = v;
    }
    if let Some(v) = similarity_boost {
        settings.similarity_boost = v;
    }
    if let Some(v) = style {
        settings.style = v;
    }
    if let Some(v) = speaker_boost {
        settings.use_speaker_boost = v;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_preset_matches_phoenix_defaults() {
        let s = preset_voice_settings("high");
        assert!((s.stability - 0.35).abs() < f64::EPSILON);
        assert!((s.similarity_boost - 0.9).abs() < f64::EPSILON);
        assert!((s.style - 0.15).abs() < f64::EPSILON);
        assert!(s.use_speaker_boost);
    }

    #[test]
    fn overrides_replace_preset_fields() {
        let s = voice_settings_for(Some("high"), Some(0.5), None, Some(0.2), Some(false));
        assert!((s.stability - 0.5).abs() < f64::EPSILON);
        assert!((s.similarity_boost - 0.9).abs() < f64::EPSILON);
        assert!((s.style - 0.2).abs() < f64::EPSILON);
        assert!(!s.use_speaker_boost);
    }
}
