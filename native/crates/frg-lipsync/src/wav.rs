pub struct Audio {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Audio {
    pub fn duration(&self) -> f32 {
        if self.rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.rate as f32
        }
    }
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

pub fn read_wav(bytes: &[u8]) -> Result<Audio, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF WAVE file".into());
    }
    let mut at = 12;
    let mut format: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let declared = u32_at(bytes, at + 4) as usize;
        let body = at + 8;
        let size = declared.min(bytes.len() - body);
        if id == b"fmt " {
            if size < 16 {
                return Err("fmt chunk is too short".into());
            }
            let mut tag = u16_at(bytes, body);
            if tag == 0xFFFE {
                if size < 26 {
                    return Err("extensible fmt chunk is too short".into());
                }
                tag = u16_at(bytes, body + 24);
            }
            format = Some((tag, u16_at(bytes, body + 2), u32_at(bytes, body + 4), u16_at(bytes, body + 14)));
        } else if id == b"data" {
            data = Some(&bytes[body..body + size]);
            break;
        }
        at = body + declared + (declared & 1);
    }
    let (tag, channels, rate, bits) = format.ok_or("the file has no fmt chunk")?;
    let data = data.ok_or("the file has no data chunk")?;
    if channels == 0 || rate == 0 {
        return Err("the fmt chunk has zero channels or a zero sample rate".into());
    }
    let width = (bits / 8) as usize;
    if !matches!((tag, bits), (1, 8) | (1, 16) | (1, 24) | (1, 32) | (3, 32) | (3, 64)) {
        return Err(format!("unsupported WAV encoding (format {tag}, {bits} bits); use 8, 16, 24 or 32 bit PCM or 32 or 64 bit float"));
    }
    let frame = width * channels as usize;
    let frames = data.len() / frame;
    let mut samples = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut sum = 0.0f32;
        for c in 0..channels as usize {
            let i = f * frame + c * width;
            sum += match (tag, bits) {
                (1, 8) => (data[i] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([data[i], data[i + 1]]) as f32 / 32768.0,
                (1, 24) => (((data[i] as i32) << 8 | (data[i + 1] as i32) << 16 | (data[i + 2] as i32) << 24) >> 8) as f32 / 8388608.0,
                (1, 32) => i32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as f32 / 2147483648.0,
                (3, 32) => f32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]),
                _ => f64::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3], data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as f32,
            };
        }
        let mono = sum / channels as f32;
        samples.push(if mono.is_finite() { mono } else { 0.0 });
    }
    if samples.is_empty() {
        return Err("the file holds no audio samples".into());
    }
    Ok(Audio { rate, samples })
}
