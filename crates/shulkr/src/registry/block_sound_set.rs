use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockSoundSet {
    #[serde(default = "one")]
    pub volume: f32,
    #[serde(default = "one")]
    pub pitch: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub break_sound: Option<BlockSound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_sound: Option<BlockSound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_sound: Option<BlockSound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_sound: Option<BlockSound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fall_sound: Option<BlockSound>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BlockSound {
    Registered(String),
    Direct {
        sound_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<f32>,
    },
}

const fn one() -> f32 {
    1.0
}
