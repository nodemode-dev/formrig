use crate::wav::Audio;
use crate::Cue;

pub const HOP: f32 = 0.01;
const WINDOW: f32 = 0.03;
const MIN_CUE: usize = 3;
const CLOSURE_MAX: usize = 12;

pub struct Basic {
    pub cues: Vec<Cue>,
    pub jaw: Vec<f32>,
    pub duration: f32,
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

struct Frame {
    db: f32,
    low: f64,
    f1: f64,
    f2: f64,
    high: f64,
    c1: f64,
    c2: f64,
}

fn centroid(power: &[f64], rate: f64, n: usize, lo: f64, hi: f64) -> (f64, f64) {
    let (mut sum, mut moment) = (0.0, 0.0);
    for (i, p) in power.iter().enumerate().skip(1) {
        let f = i as f64 * rate / n as f64;
        if f >= lo && f < hi {
            sum += p;
            moment += p * f;
        }
    }
    (sum, if sum > 1e-18 { moment / sum } else { 0.0 })
}

fn peak(power: &[f64], rate: f64, n: usize, lo: f64, hi: f64) -> f64 {
    let bin = rate / n as f64;
    let half = ((100.0 / bin).round() as usize).max(1);
    let (first, last) = ((lo / bin) as usize, ((hi / bin) as usize).min(power.len() - 1));
    let mut best = (0.0, 0.0);
    for i in first..=last {
        let from = i.saturating_sub(half);
        let to = (i + half).min(power.len() - 1);
        let level: f64 = power[from..=to].iter().sum();
        if level > best.0 {
            best = (level, i as f64 * bin);
        }
    }
    best.1
}

fn analyse(audio: &Audio, count: usize) -> Vec<Frame> {
    let rate = audio.rate as f64;
    let want = (WINDOW * audio.rate as f32) as usize;
    let n = want.max(256).next_power_of_two();
    let nyq = rate / 2.0;
    let high_lo = 3500.0f64.min(nyq * 0.6);
    let high_hi = nyq * 0.95;
    let f2_hi = 3200.0f64.min(high_lo);
    let hann: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()).collect();
    let mut frames = Vec::with_capacity(count);
    let (mut re, mut im) = (vec![0.0; n], vec![0.0; n]);
    for k in 0..count {
        let centre = ((k as f32 + 0.5) * HOP * audio.rate as f32) as i64;
        let first = centre - (n / 2) as i64;
        let mut energy = 0.0f64;
        let mut seen = 0usize;
        for i in 0..n {
            let at = first + i as i64;
            let s = if at >= 0 && (at as usize) < audio.samples.len() { audio.samples[at as usize] as f64 } else { 0.0 };
            if (i as i64 - (n / 2) as i64).unsigned_abs() as usize <= want / 2 {
                energy += s * s;
                seen += 1;
            }
            re[i] = s * hann[i];
            im[i] = 0.0;
        }
        let rms = (energy / seen.max(1) as f64).sqrt();
        let db = if rms > 1e-5 { 20.0 * rms.log10() as f32 } else { -100.0 };
        fft(&mut re, &mut im);
        let power: Vec<f64> = (0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect();
        let (low, _) = centroid(&power, rate, n, 80.0, 250.0);
        let (f1, _) = centroid(&power, rate, n, 250.0, 1000.0);
        let (f2, _) = centroid(&power, rate, n, 1000.0, f2_hi);
        let c1 = peak(&power, rate, n, 250.0, 1000.0);
        let c2 = peak(&power, rate, n, (c1 + 300.0).max(700.0), f2_hi);
        let (high, _) = centroid(&power, rate, n, high_lo, high_hi);
        frames.push(Frame { db, low, f1, f2, high, c1, c2 });
    }
    frames
}

fn percentile(sorted: &[f32], q: f32) -> f32 {
    sorted[((sorted.len() - 1) as f32 * q) as usize]
}

fn vowel(f: &Frame) -> char {
    if f.c1 >= 700.0 {
        'D'
    } else if f.c1 >= 560.0 {
        'C'
    } else if f.c2 >= 1700.0 {
        'B'
    } else if f.c2 < 1100.0 {
        if f.c1 < 420.0 {
            'F'
        } else {
            'E'
        }
    } else {
        'C'
    }
}

fn label(f: &Frame, threshold: f32) -> char {
    if f.db < threshold {
        return 'S';
    }
    let total = f.low + f.f1 + f.f2 + f.high + 1e-18;
    if f.high / total > 0.45 {
        'B'
    } else {
        vowel(f)
    }
}

fn smooth_labels(labels: &[char]) -> Vec<char> {
    let mut out = labels.to_vec();
    for i in 1..labels.len().saturating_sub(1) {
        let (a, b, c) = (labels[i - 1], labels[i], labels[i + 1]);
        if a == c && b != a {
            out[i] = a;
        }
    }
    out
}

fn closures(labels: &mut [char]) {
    let mut i = 0;
    while i < labels.len() {
        if labels[i] != 'S' {
            i += 1;
            continue;
        }
        let start = i;
        while i < labels.len() && labels[i] == 'S' {
            i += 1;
        }
        let inside = start > 0 && i < labels.len();
        let value = if inside && i - start <= CLOSURE_MAX { 'A' } else { 'X' };
        for l in &mut labels[start..i] {
            *l = value;
        }
    }
}

fn runs(labels: &[char]) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    for &l in labels {
        match out.last_mut() {
            Some(last) if last.0 == l => last.1 += 1,
            _ => out.push((l, 1)),
        }
    }
    out
}

fn absorb_short(mut list: Vec<(char, usize)>) -> Vec<(char, usize)> {
    while let Some(i) = list.iter().enumerate().find(|(_, r)| r.1 < MIN_CUE && list.len() > 1).map(|(i, _)| i) {
        let into = if i == 0 || (i + 1 < list.len() && list[i - 1].1 < list[i + 1].1) { i + 1 } else { i - 1 };
        list[into].1 += list[i].1;
        list.remove(i);
        let mut merged: Vec<(char, usize)> = Vec::new();
        for r in list {
            match merged.last_mut() {
                Some(last) if last.0 == r.0 => last.1 += r.1,
                _ => merged.push(r),
            }
        }
        list = merged;
    }
    list
}

pub fn analyze(audio: &Audio) -> Basic {
    let duration = audio.duration();
    let count = ((duration / HOP).ceil() as usize).max(1);
    let frames = analyse(audio, count);
    let mut sorted: Vec<f32> = frames.iter().map(|f| f.db).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let floor = percentile(&sorted, 0.1);
    let peak = percentile(&sorted, 0.95);
    let threshold = if peak < -60.0 { f32::INFINITY } else { (floor + 0.3 * (peak - floor)).max(peak - 40.0) };
    let raw: Vec<char> = frames.iter().map(|f| label(f, threshold)).collect();
    let mut labels = smooth_labels(&raw);
    closures(&mut labels);
    let list = absorb_short(runs(&labels));
    let mut cues = Vec::with_capacity(list.len());
    let mut at = 0usize;
    for (value, length) in list {
        let start = at as f32 * HOP;
        at += length;
        let end = if at >= count { duration } else { at as f32 * HOP };
        cues.push(Cue { start: round3(start), end: round3(end), value: value.to_string() });
    }
    let span = (peak - threshold).max(1.0);
    let env: Vec<f32> = frames.iter().map(|f| if f.db < threshold { 0.0 } else { ((f.db - threshold) / span).clamp(0.0, 1.0) }).collect();
    let jaw = (0..count)
        .map(|i| {
            let a = env[i.saturating_sub(1)];
            let c = env[(i + 1).min(count - 1)];
            round3((a + env[i] + c) / 3.0)
        })
        .collect();
    Basic { cues, jaw, duration: round3(duration) }
}

fn round3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}
