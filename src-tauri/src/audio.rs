use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig, I24, U24};

const CHANNEL_CAPACITY: usize = 32;
const MAX_VOICES: usize = 24;
const NOTE_SECONDS: f32 = 0.24;
const ATTACK_SECONDS: f32 = 0.006;
const RELEASE_START: f32 = 0.7;
const MAX_AMPLITUDE: f32 = 0.5;
const IDLE_RELEASE: Duration = Duration::from_millis(800);
const RETRY_BACKOFF: Duration = Duration::from_secs(2);
const MAX_STREAM_IDLE: Duration = Duration::from_millis(1500);
const MIXER_POLL: Duration = Duration::from_millis(50);
const BASE_MIDI: u32 = 48;
const CYCLE_KEYS: usize = 48;
const KEYS_PER_OCTAVE: usize = 12;

/// The player starts the audio thread on the first note request.
/// The stream opens only on the audio thread. The device worker
/// makes a short queue push and does not wait for audio work.
pub(crate) struct KeySoundPlayer {
    sender: Mutex<Option<SyncSender<NoteRequest>>>,
}

struct NoteRequest {
    frequencies: Vec<f32>,
    volume: u16,
}

impl KeySoundPlayer {
    pub(crate) fn new() -> Self {
        Self {
            sender: Mutex::new(None),
        }
    }

    pub(crate) fn play(&self, keys: &[(u8, u8)], cols: u8, volume: u16) {
        let frequencies = pitches_for_keys(keys, cols);
        if frequencies.is_empty() || volume == 0 {
            return;
        }
        let request = NoteRequest {
            frequencies,
            volume: volume.min(100),
        };
        let mut sender = self
            .sender
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if sender.is_none() {
            let (tx, rx) = mpsc::sync_channel(CHANNEL_CAPACITY);
            let spawned = thread::Builder::new()
                .name("padlet-key-sounds".to_string())
                .spawn(move || run(rx));
            if spawned.is_err() {
                return;
            }
            *sender = Some(tx);
        }
        match sender
            .as_ref()
            .expect("the sender exists after the spawn step")
            .try_send(request)
        {
            Ok(()) | Err(TrySendError::Full(_)) => {}
            Err(TrySendError::Disconnected(_)) => {
                *sender = None;
            }
        }
    }
}

/// Map a key position to a note in a four-octave cycle.
/// The map cycles each 48 keys. MIDI 48 is the base note.
/// `((index % 12) * 7 % 12)` gives the pitch class in the octave.
/// The octave adds 12 MIDI notes for each block of 12 keys.
/// The maximum MIDI note is 95. The range stays below 2 kHz.
pub(crate) fn pitch_hz(row: u8, col: u8, cols: u8) -> f32 {
    let index = usize::from(row) * usize::from(cols) + usize::from(col);
    frequency_for_index(index)
}

fn midi_for_index(index: usize) -> u32 {
    let cycled = index % CYCLE_KEYS;
    let octave = (cycled / KEYS_PER_OCTAVE) as u32;
    let within = cycled % KEYS_PER_OCTAVE;
    let pitch_class = ((within * 7) % KEYS_PER_OCTAVE) as u32;
    BASE_MIDI + octave * 12 + pitch_class
}

fn frequency_for_index(index: usize) -> f32 {
    let midi = midi_for_index(index);
    440.0 * 2_f32.powf((midi as f32 - 69.0) / 12.0)
}

pub(crate) fn pitches_for_keys(keys: &[(u8, u8)], cols: u8) -> Vec<f32> {
    if cols == 0 {
        return Vec::new();
    }
    keys.iter()
        .map(|(row, col)| pitch_hz(*row, *col, cols))
        .collect()
}

fn gain_for_volume(volume: u16) -> f32 {
    MAX_AMPLITUDE * f32::from(volume.min(100)) / 100.0
}

fn envelope(position: u64, total_frames: u64, sample_rate: u32) -> f32 {
    if total_frames == 0 || position >= total_frames {
        return 0.0;
    }
    let sample_rate = sample_rate.max(1) as f32;
    let attack_frames = (sample_rate * ATTACK_SECONDS).max(1.0);
    let attack = if (position as f32) < attack_frames {
        let step = position as f32 / attack_frames;
        0.5 - 0.5 * (std::f32::consts::PI * step).cos()
    } else {
        1.0
    };
    let progress = position as f32 / total_frames as f32;
    let decay = (-3.0 * progress).exp();
    let release = if progress <= RELEASE_START {
        1.0
    } else {
        let step = (progress - RELEASE_START) / (1.0 - RELEASE_START);
        0.5 + 0.5 * (std::f32::consts::PI * step).cos()
    };
    (attack * decay * release).clamp(0.0, 1.0)
}

struct Voice {
    phase: f32,
    phase_step: f32,
    position: u64,
    total_frames: u64,
    sample_rate: u32,
    amplitude: f32,
}

impl Voice {
    fn new(frequency: f32, sample_rate: u32, amplitude: f32) -> Self {
        let sample_rate = sample_rate.max(1);
        let total_frames = ((sample_rate as f32 * NOTE_SECONDS).round() as u64).max(1);
        Self {
            phase: 0.0,
            phase_step: std::f32::consts::TAU * frequency / sample_rate as f32,
            position: 0,
            total_frames,
            sample_rate,
            amplitude,
        }
    }

    fn next_sample(&mut self) -> f32 {
        if self.position >= self.total_frames {
            return 0.0;
        }
        let shape =
            self.phase.sin() + 0.35 * (2.0 * self.phase).sin() + 0.12 * (3.0 * self.phase).sin();
        let value = shape
            * 0.68
            * envelope(self.position, self.total_frames, self.sample_rate)
            * self.amplitude;
        self.phase += self.phase_step;
        if self.phase >= std::f32::consts::TAU {
            self.phase %= std::f32::consts::TAU;
        }
        self.position += 1;
        value
    }
}

#[derive(Default)]
struct Mixer {
    voices: Vec<Voice>,
}

impl Mixer {
    fn push_request(&mut self, request: NoteRequest, sample_rate: u32) {
        let count = request.frequencies.len().max(1) as f32;
        let amplitude = gain_for_volume(request.volume) / count.sqrt();
        for frequency in request.frequencies {
            self.voices
                .push(Voice::new(frequency, sample_rate, amplitude));
        }
        if self.voices.len() > MAX_VOICES {
            let excess = self.voices.len() - MAX_VOICES;
            self.voices.drain(0..excess);
        }
    }

    fn is_empty(&self) -> bool {
        self.voices.is_empty()
    }

    fn render_frame(&mut self) -> f32 {
        let mut sum = 0.0;
        for voice in &mut self.voices {
            sum += voice.next_sample();
        }
        self.voices
            .retain(|voice| voice.position < voice.total_frames);
        sum.clamp(-1.0, 1.0)
    }
}

fn run(receiver: Receiver<NoteRequest>) {
    let mixer = Arc::new(Mutex::new(Mixer::default()));
    let mut stream: Option<cpal::Stream> = None;
    let mut sample_rate = 0;
    let mut next_attempt = Instant::now();
    let mut last_activity = Instant::now();
    let mut idle_since: Option<Instant> = None;

    loop {
        let wait = if stream.is_some() {
            MIXER_POLL
        } else {
            Duration::from_secs(3600)
        };
        match receiver.recv_timeout(wait) {
            Ok(request) => {
                if stream.is_none() {
                    if Instant::now() < next_attempt {
                        continue;
                    }
                    match open_stream(Arc::clone(&mixer)) {
                        Ok((opened, rate)) => {
                            push_request(&mixer, request, rate);
                            match opened.play() {
                                Ok(()) => {
                                    stream = Some(opened);
                                    sample_rate = rate;
                                    last_activity = Instant::now();
                                    idle_since = None;
                                }
                                Err(error) => {
                                    eprintln!("key sound stream failed: {error}");
                                    clear_mixer(&mixer);
                                    next_attempt = Instant::now() + RETRY_BACKOFF;
                                }
                            }
                        }
                        Err(error) => {
                            eprintln!("key sounds are not available: {error}");
                            next_attempt = Instant::now() + RETRY_BACKOFF;
                        }
                    }
                } else {
                    push_request(&mixer, request, sample_rate);
                    last_activity = Instant::now();
                    idle_since = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if stream.is_some() {
                    if last_activity.elapsed() >= MAX_STREAM_IDLE {
                        stream = None;
                        sample_rate = 0;
                        idle_since = None;
                        clear_mixer(&mixer);
                    } else if mixer_is_empty(&mixer) {
                        let since = idle_since.get_or_insert_with(Instant::now);
                        if since.elapsed() >= IDLE_RELEASE {
                            stream = None;
                            sample_rate = 0;
                            idle_since = None;
                        }
                    } else {
                        idle_since = None;
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn push_request(mixer: &Arc<Mutex<Mixer>>, request: NoteRequest, sample_rate: u32) {
    mixer
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .push_request(request, sample_rate);
}

fn clear_mixer(mixer: &Arc<Mutex<Mixer>>) {
    mixer
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .voices
        .clear();
}

fn mixer_is_empty(mixer: &Arc<Mutex<Mixer>>) -> bool {
    mixer
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .is_empty()
}

fn open_stream(mixer: Arc<Mutex<Mixer>>) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "no output device".to_string())?;
    let supported = device
        .default_output_config()
        .map_err(|error| error.to_string())?;
    let sample_format = supported.sample_format();
    let sample_rate = supported.sample_rate();
    let channels = supported.channels();
    let config: StreamConfig = supported.into();
    let err_fn = |error: cpal::Error| {
        eprintln!("key sound stream error: {error}");
    };
    let stream = match sample_format {
        SampleFormat::F32 => {
            build_stream::<f32>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::F64 => {
            build_stream::<f64>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::I8 => {
            build_stream::<i8>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::I16 => {
            build_stream::<i16>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::I24 => {
            build_stream::<I24>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::I32 => {
            build_stream::<i32>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::I64 => {
            build_stream::<i64>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::U8 => {
            build_stream::<u8>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::U16 => {
            build_stream::<u16>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::U24 => {
            build_stream::<U24>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::U32 => {
            build_stream::<u32>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        SampleFormat::U64 => {
            build_stream::<u64>(&device, config, channels, Arc::clone(&mixer), err_fn)?
        }
        other => return Err(format!("unsupported sample format {other}")),
    };
    Ok((stream, sample_rate))
}

fn build_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    channels: u16,
    mixer: Arc<Mutex<Mixer>>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    use cpal::traits::DeviceTrait as _;

    let channels = usize::from(channels.max(1));
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _info| {
                let mut mixer = mixer.lock().unwrap_or_else(|poison| poison.into_inner());
                if mixer.is_empty() {
                    for sample in data.iter_mut() {
                        *sample = T::from_sample(0.0);
                    }
                    return;
                }
                for frame in data.chunks_mut(channels) {
                    let value: T = T::from_sample(mixer.render_frame());
                    frame.fill(value);
                }
            },
            err_fn,
            None,
        )
        .map_err(|error| error.to_string())?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn pitches(rows: u8, cols: u8) -> Vec<f32> {
        (0..rows)
            .flat_map(|row| (0..cols).map(move |col| pitch_hz(row, col, cols)))
            .collect()
    }

    #[test]
    fn pitches_are_distinct_for_4x4_and_4x12() {
        for (rows, cols) in [(4, 4), (4, 12)] {
            let values = pitches(rows, cols);
            let unique: HashSet<u32> = values.iter().map(|freq| freq.to_bits()).collect();
            assert_eq!(unique.len(), values.len());
            assert!(values.iter().all(|freq| *freq >= 130.0 && *freq < 2_000.0));
        }
        assert_eq!(midi_for_index(0), 48);
        assert_eq!(midi_for_index(47), 89);
        assert!((pitches(4, 4)[0] - 130.81).abs() < 0.1);
        assert!((pitches(4, 12)[47] - 1_396.91).abs() < 0.1);
    }

    #[test]
    fn neighboring_notes_form_fifths_or_fourths() {
        for index in 0..47 {
            let step = midi_for_index(index + 1).abs_diff(midi_for_index(index));
            assert!(step == 5 || step == 7, "index {index} step {step}");
        }
        assert_eq!(midi_for_index(1).abs_diff(midi_for_index(0)), 7);
        assert_eq!(midi_for_index(2).abs_diff(midi_for_index(1)), 5);
    }

    #[test]
    fn pitch_uses_row_times_cols_plus_col() {
        assert_eq!(midi_for_index(6), 54);
        assert_eq!(pitch_hz(1, 2, 4), frequency_for_index(6));
        assert!((pitch_hz(1, 2, 4) - 185.0).abs() < 0.1);
        assert_eq!(midi_for_index(47), 89);
        assert_eq!(pitch_hz(3, 11, 12), frequency_for_index(47));
        assert_eq!(midi_for_index(15), 69);
        let chord = pitches_for_keys(&[(0, 0), (0, 2), (3, 3)], 4);
        assert!((chord[0] - 130.81).abs() < 0.1);
        assert!((chord[1] - 146.83).abs() < 0.1);
        assert!((chord[2] - 440.0).abs() < 0.1);
        assert!(pitches_for_keys(&[(0, 0)], 0).is_empty());
    }

    #[test]
    fn large_matrix_pitches_stay_in_the_safe_range() {
        for index in [0usize, 47, 48, 90, 95, 96, 1_000, 65_280, usize::MAX] {
            let freq = frequency_for_index(index);
            assert!(freq.is_finite(), "index {index} freq {freq}");
            assert!(
                (130.0..2_000.0).contains(&freq),
                "index {index} freq {freq}"
            );
            assert!(midi_for_index(index) <= 95, "index {index}");
        }
        assert_eq!(frequency_for_index(48), frequency_for_index(0));
        assert_eq!(frequency_for_index(49), frequency_for_index(1));
        assert_eq!(frequency_for_index(96), frequency_for_index(0));
        assert_eq!(midi_for_index(90), 90);
        for (row, col, cols) in [(255_u8, 255_u8, 255_u8), (255, 254, 255), (200, 7, 31)] {
            let freq = pitch_hz(row, col, cols);
            assert!(freq.is_finite());
            assert!((130.0..2_000.0).contains(&freq));
        }
        assert_eq!(pitch_hz(255, 255, 255), frequency_for_index(0));
    }

    #[test]
    fn gain_scales_with_volume_and_clamps() {
        assert_eq!(gain_for_volume(0), 0.0);
        assert!((gain_for_volume(35) - 0.175).abs() < f32::EPSILON);
        assert!((gain_for_volume(100) - MAX_AMPLITUDE).abs() < f32::EPSILON);
        assert!((gain_for_volume(250) - MAX_AMPLITUDE).abs() < f32::EPSILON);
    }

    #[test]
    fn zero_volume_and_empty_keys_do_not_start_the_player() {
        let player = KeySoundPlayer::new();
        player.play(&[], 4, 35);
        player.play(&[(0, 0)], 4, 0);
        let sender = player
            .sender
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        assert!(sender.is_none());
    }

    #[test]
    fn envelope_starts_and_ends_at_zero() {
        let total = 4_800_u64;
        assert_eq!(envelope(0, total, 48_000), 0.0);
        assert!(envelope(800, total, 48_000) > 0.5);
        assert!(envelope(total - 1, total, 48_000) < 0.01);
        assert_eq!(envelope(total, total, 48_000), 0.0);
        for position in (0..total).step_by(37) {
            let value = envelope(position, total, 48_000);
            assert!((0.0..=1.0).contains(&value));
        }
    }

    #[test]
    fn mixer_renders_a_brief_tone_and_then_expires() {
        let mut mixer = Mixer::default();
        mixer.push_request(
            NoteRequest {
                frequencies: vec![440.0],
                volume: 35,
            },
            48_000,
        );
        assert_eq!(mixer.render_frame(), 0.0);
        let mut heard = false;
        for _ in 0..20_000 {
            let sample = mixer.render_frame();
            assert!(sample.is_finite() && (-1.0..=1.0).contains(&sample));
            if sample.abs() > 0.01 {
                heard = true;
            }
        }
        assert!(heard);
        assert!(mixer.is_empty());
    }

    #[test]
    fn mixer_clamps_a_chord_inside_the_sample_range() {
        let mut mixer = Mixer::default();
        mixer.push_request(
            NoteRequest {
                frequencies: (0..24).map(frequency_for_index).collect(),
                volume: 100,
            },
            48_000,
        );
        for _ in 0..2_000 {
            let sample = mixer.render_frame();
            assert!(sample.is_finite() && (-1.0..=1.0).contains(&sample));
        }
    }
}
