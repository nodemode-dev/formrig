#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub joint: String,
    pub times: Vec<f32>,
    pub rotations: Vec<[f32; 4]>,
    pub translations: Vec<[f32; 3]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Clip {
    pub name: String,
    pub source: String,
    pub fps: f32,
    pub duration: f32,
    pub tracks: Vec<Track>,
}
