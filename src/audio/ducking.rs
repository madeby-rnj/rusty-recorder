use super::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ducking {
    pub enabled: bool,
    pub db: u8,
}
impl Default for Ducking {
    fn default() -> Self {
        Self {
            enabled: true,
            db: 18,
        }
    }
}
const BLOCK: usize = RATE / 100;
const ATTACK: usize = 4;
const HOLD: usize = 18;
const RELEASE: usize = 36;
const SUPPORT: usize = ATTACK + HOLD + RELEASE;
const CONFIRM: usize = 3;
pub(super) struct Envelope {
    start: usize,
    values: Vec<f64>,
}
fn voiced(samples: &[i64], speaking: bool) -> bool {
    let threshold = if speaking { 290. } else { 460. };
    (0..2).any(|channel| {
        let (mut sum, mut sq, mut diff) = (0., 0., 0.);
        let mut prev = samples[channel] as f64;
        for &v in samples[channel..].iter().step_by(2) {
            let x = v as f64;
            sum += x;
            sq += x * x;
            diff += (x - prev) * (x - prev);
            prev = x;
        }
        let ac = sq - sum * sum / BLOCK as f64;
        ac >= threshold * threshold * BLOCK as f64 && diff > ac * 0.00010 && diff < ac * 0.45
    })
}
const WINDOW: usize = 3;
fn quiet_voice(samples: &[i64]) -> bool {
    const DECIMATE: usize = 8;
    const N: usize = BLOCK * WINDOW / DECIMATE;
    if samples.len() != 2 * BLOCK * WINDOW {
        return false;
    }
    (0..2).any(|ch| {
        let mut wave = [0f64; N];
        let mut sum = 0.;
        for (dst, group) in wave.iter_mut().zip(samples.chunks_exact(2 * DECIMATE)) {
            *dst = group[ch..].iter().step_by(2).sum::<i64>() as f64 / DECIMATE as f64;
            sum += *dst;
        }
        let mut power = 0.;
        for v in &mut wave {
            *v -= sum / N as f64;
            power += *v * *v;
        }
        if power < 24. * 24. * N as f64 {
            return false;
        }
        let slope = wave.windows(2).map(|p| (p[1] - p[0]).powi(2)).sum::<f64>();
        if slope < power * 0.008 || slope > power * 1.3 {
            return false;
        }
        let energies = std::array::from_fn::<_, WINDOW, _>(|i| {
            wave[i * N / WINDOW..(i + 1) * N / WINDOW]
                .iter()
                .map(|x| x * x)
                .sum::<f64>()
        });
        if energies.iter().any(|&e| e < power * 0.025) {
            return false;
        }
        let curvature = wave
            .windows(3)
            .map(|p| (p[0] - 2. * p[1] + p[2]).powi(2))
            .sum::<f64>();
        if slope < power * 0.024 && curvature * power < 1.25 * slope * slope {
            return false;
        }
        let mut left = power;
        let mut right = power;
        for lag in 1..=RATE / DECIMATE / 78 {
            left -= wave[N - lag].powi(2);
            right -= wave[lag - 1].powi(2);
            if lag < RATE / DECIMATE / 400 {
                continue;
            }
            let dot = wave[lag..]
                .iter()
                .zip(&wave)
                .map(|(a, b)| a * b)
                .sum::<f64>();
            if dot > 0. && dot * dot > 0.52 * 0.52 * left * right {
                return true;
            }
        }
        false
    })
}
fn response(age: usize) -> f64 {
    let x = if age < ATTACK {
        age as f64 / ATTACK as f64
    } else {
        (SUPPORT - age) as f64 / RELEASE as f64
    }
    .min(1.);
    x * x * (3. - 2. * x)
}
impl Envelope {
    pub(super) fn new(audio: &Tracks, first: usize, count: usize) -> io::Result<Option<Self>> {
        if !audio.ducking.enabled || count == 0 {
            return Ok(None);
        }
        let start = (first / BLOCK).saturating_sub(SUPPORT + 2 * CONFIRM + 12 + WINDOW) * BLOCK;
        let stop = (first + count).div_ceil(BLOCK) * BLOCK;
        let available = |id, lo| {
            audio.lanes.music.iter().any(|p| {
                p.channel == Some(id)
                    && p.end * TICK > lo
                    && p.start * TICK < stop
                    && audio.active(p)
            })
        };
        if !available(0, first) || !available(1, start) {
            return Ok(None);
        }
        let (mic, _) = audio.accumulate(start, stop - start, true, None)?;
        let mut values = vec![1f64; mic.len() / (2 * BLOCK) + 1];
        let depth = 1. - 10f64.powf(-(audio.ducking.db as f64) / 20.);
        let mut run = 0;
        let mut last_strong = None;
        let mut onset = 0;
        for (i, block) in mic.chunks_exact(2 * BLOCK).enumerate() {
            let end = (i + 1) * 2 * BLOCK;
            let strong = voiced(block, false)
                || (i + 1 >= WINDOW && quiet_voice(&mic[end - WINDOW * 2 * BLOCK..end]));
            let sustain = last_strong.is_some_and(|last| i - last <= 12);
            run = if strong || sustain && voiced(block, true) {
                run + 1
            } else {
                0
            };
            onset = if strong { onset + 1 } else { 0 };
            if onset >= CONFIRM {
                last_strong = Some(i);
            }
            if run >= CONFIRM {
                for (age, gain) in values[i + 1..].iter_mut().take(SUPPORT).enumerate() {
                    *gain = gain.min(1. - depth * response(age));
                }
            }
        }
        Ok(Some(Self { start, values }))
    }
    pub(super) fn gain(&self, t: usize) -> f64 {
        let sample = t - self.start;
        let i = sample / BLOCK;
        self.values[i]
            + (self.values[i + 1] - self.values[i]) * (sample % BLOCK) as f64 / BLOCK as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_silence_hiss_and_short_transients() {
        assert!(!voiced(&[0; BLOCK * 2], false));
        assert!(!voiced(&[2000; BLOCK * 2], false));
        let hiss: Vec<_> = (0..BLOCK * 2)
            .map(|i| if i % 4 < 2 { 2500 } else { -2500 })
            .collect();
        assert!(!voiced(&hiss, false));
        let soft: Vec<_> = (0..BLOCK * 2)
            .map(|i| {
                (540. * (std::f64::consts::TAU * 200. * (i / 2) as f64 / RATE as f64).sin()) as i64
            })
            .collect();
        assert!(!voiced(&soft, false));
        assert!(voiced(&soft, true));
        let mut pop = vec![0; BLOCK * 2];
        pop[120] = 10000;
        assert!(!voiced(&pop, false));
    }
    #[test]
    fn quiet_voice_gate() {
        let wave = |frequency: f64, level: f64| {
            (0..WINDOW * BLOCK)
                .flat_map(|i| {
                    let phase = std::f64::consts::TAU * frequency * i as f64 / RATE as f64;
                    [0, (level * phase.sin()) as i64]
                })
                .collect::<Vec<_>>()
        };
        assert!(quiet_voice(&wave(175., 75.)));
        assert!(!quiet_voice(&wave(60., 200.)));
        assert!(!quiet_voice(&wave(120., 200.)));
        assert!(!quiet_voice(&wave(200., 10.)));
        assert!(!quiet_voice(&vec![180; WINDOW * 2 * BLOCK]));
        let mut seed = 177u32;
        let noise = (0..WINDOW * 2 * BLOCK)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as i64 - 128
            })
            .collect::<Vec<_>>();
        assert!(!quiet_voice(&noise));
    }
    #[test]
    fn quiet_recorded_mic_reduces_only_system_during_speech() {
        let dir = std::env::current_dir()
            .unwrap()
            .join(".build/ducking")
            .join(storage::stamp());
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..2 {
            let mut data = Vec::new();
            for t in 0..2 * RATE {
                let x = t as f64 / RATE as f64;
                let phase = std::f64::consts::TAU * 165. * x;
                let voice = if (0.2..0.8).contains(&x) {
                    ((105. + 30. * (x * 31.).sin()) * (phase.sin() + 0.4 * (2. * phase).sin()))
                        as i16
                } else {
                    0
                };
                for sample in if i == 0 { [18000i16, 0] } else { [0, voice] } {
                    data.extend(sample.to_le_bytes());
                }
            }
            std::fs::write(dir.join(storage::PCM[i]), data).unwrap();
        }
        let mut tracks = Tracks::reopen(&dir, 2 * FPS).unwrap();
        assert_eq!(tracks.channel_row(0), Some(0));
        assert_eq!(tracks.channel_row(1), Some(1));
        let mixed = tracks.mix(0, 2 * RATE).unwrap();
        assert_eq!(mixed[0], 18000);
        assert!((mixed[RATE] - 2266).abs() <= 2);
        assert_eq!(mixed[3 * RATE], 18000);
        for chunk in [RATE / 20, RATE / 30] {
            let at = RATE / 2 + 81;
            assert_eq!(
                tracks.mix(at, chunk).unwrap(),
                mixed[2 * at..2 * (at + chunk)]
            );
        }
        tracks.ducking.enabled = false;
        let original = tracks.mix(0, 2 * RATE).unwrap();
        assert!(mixed
            .chunks_exact(2)
            .zip(original.chunks_exact(2))
            .all(|(a, b)| a[1] == b[1] && b[0] == 18000));
    }
    #[test]
    fn post_fader_ducking_tracks_source_edits_and_seeks() {
        let dir = std::env::current_dir()
            .unwrap()
            .join(".build/ducking")
            .join(storage::stamp());
        std::fs::create_dir_all(&dir).unwrap();
        let mut tracks = Tracks::default();
        for ch in 0..2 {
            let file = dir.join(storage::PCM[ch]);
            let mut samples = Vec::new();
            for i in 0..2 * RATE {
                let tone = if (20 * BLOCK..60 * BLOCK).contains(&i) {
                    (6000. * (std::f64::consts::TAU * 200. * i as f64 / RATE as f64).sin()) as i16
                } else {
                    0
                };
                for x in if ch == 0 { [10000i16, 0] } else { [0, tone] } {
                    samples.extend(x.to_le_bytes());
                }
            }
            std::fs::write(&file, samples).unwrap();
            tracks.files[ch] = Some(Arc::new(File::open(file).unwrap()));
        }
        tracks.finish_tracks(2 * FPS);
        let mic = &mut tracks.lanes.music[1];
        mic.start = 18;
        mic.offset = 6;
        mic.end = 2 * FPS;
        assert!(tracks.ducking.enabled);
        tracks.ducking.enabled = false;
        let dry = tracks.mix(0, 2 * RATE).unwrap();
        assert!(dry.chunks_exact(2).all(|s| s[0] == 10000));
        tracks.ducking.enabled = true;
        let wet = tracks.mix(0, 2 * RATE).unwrap();
        let at = |b: usize| wet[2 * b * BLOCK];
        assert_eq!(at(42), 10000);
        assert!(at(43) > at(45) && at(45) > at(47));
        assert!((at(60) - 1259).abs() <= 1);
        assert_eq!(at(92), at(60));
        assert!(at(102) < at(120) && at(120) < at(141));
        assert_eq!(at(141), 10000);
        assert!(wet
            .chunks_exact(2)
            .zip(dry.chunks_exact(2))
            .all(|(a, b)| a[1] == b[1]));
        for start in [43 * BLOCK + 7, 70 * BLOCK, 117 * BLOCK + 19, 145 * BLOCK] {
            assert_eq!(
                tracks.mix(start, 1721).unwrap(),
                wet[2 * start..2 * (start + 1721)]
            );
        }
        tracks.lanes.rows.entry(1).or_default().gain = 2;
        let quiet = tracks.mix(0, 2 * RATE).unwrap();
        assert_eq!(quiet[2 * 35 * BLOCK], 10000);
        assert!((quiet[2 * 60 * BLOCK] - 1259).abs() <= 1);
        assert_eq!(quiet[2 * (60 * BLOCK + 60) + 1], 120);
        assert_eq!(quiet[2 * 141 * BLOCK], 10000);
        for at in [46 * BLOCK + 17, 60 * BLOCK + 90, 110 * BLOCK + 3] {
            assert_eq!(
                tracks.mix(at, 1600).unwrap(),
                quiet[2 * at..2 * (at + 1600)]
            );
        }
        tracks.lanes.rows.entry(1).or_default().gain = 0;
        assert_eq!(tracks.mix(60 * BLOCK, 1).unwrap(), [10000, 0]);
        tracks.lanes.rows.clear();
        tracks.ducking.db = 6;
        assert!((tracks.mix(60 * BLOCK, 1).unwrap()[0] - 5012).abs() <= 1);
        tracks.lanes.music[1].muted = true;
        assert_eq!(tracks.mix(60 * BLOCK, 1).unwrap(), [10000, 0]);
        tracks.lanes.music[1].muted = false;
        tracks.lanes.music[1].fx.set(effects::LEVEL, 0, 0);
        assert_eq!(tracks.mix(60 * BLOCK, 1).unwrap(), [10000, 0]);
        tracks.lanes.music[1].fx.set(effects::LEVEL, 0, 100);
        tracks.lanes.music[1].fx.keys.insert((effects::LEVEL, 6), 0);
        tracks.lanes.music[1]
            .fx
            .keys
            .insert((effects::LEVEL, 36), 0);
        tracks.lanes.music[1]
            .fx
            .keys
            .insert((effects::LEVEL, 37), 100);
        assert_eq!(tracks.mix(60 * BLOCK, 1).unwrap(), [10000, 0]);
        tracks.lanes.music[1].fx.keys.clear();
        tracks.lanes.music[0].muted = true;
        assert_eq!(tracks.mix(60 * BLOCK + 60, 1).unwrap(), [0, 6000]);
        tracks.lanes.music[0].muted = false;
        tracks.lanes.music.pop();
        assert_eq!(tracks.mix(60 * BLOCK, 1).unwrap(), [10000, 0]);
    }
}
