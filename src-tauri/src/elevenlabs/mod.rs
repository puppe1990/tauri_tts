mod client;
mod fake;
mod http;

pub use client::{
    ElevenLabsClient, SynthesisOptions, SynthesisResponse, VoiceInfo, MISSING_API_KEY_MESSAGE,
    MISSING_API_KEY_VOICES_MESSAGE,
};
pub use fake::FakeElevenLabsClient;
pub use http::HttpElevenLabsClient;
