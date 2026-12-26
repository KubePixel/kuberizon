//! What client mods put on the sounds in the mixer, after OpenAL's effects extension (EFX): a
//! low-pass filter per channel (`AL_FILTER_LOWPASS` on a source) and one reverb for the whole
//! output (one effect slot with the EAX reverb), fed by every sound through one filter. Their
//! parameters move in a glide of [`GLIDE`]: a new value each game tick is not heard as a click.
use mod_api::SoundReverb as Settings;

/// How long a parameter takes to reach a new value, as an exponential's time constant (seconds).
const GLIDE: f32 = 0.02;
/// The filters' reference frequency (`AL_EAXREVERB_HFREFERENCE`'s default, the low-pass's own).
const HF_REFERENCE: f32 = 5000.0;
/// Frames between two sets of a filter's coefficients while it moves; straight lines between them.
const STEP: usize = 32;
/// Metres (blocks) sound travels in a second, as the EAX definitions have it.
const SPEED_OF_SOUND: f32 = 343.3;
/// Where a treble that outlasts the rest begins to (Hz).
const SHELF_START: f32 = 1000.0;
/// Below this (-120 dB) the reverb has rung out.
const SILENCE: f32 = 1e-6;

/// EFX's low-pass: every frequency times `gain`, those at 5000 Hz times `gain_hf` too, and higher
/// ones up to `gain_hf` twice over: a second-order high shelf, as OpenAL Soft's.
#[derive(Clone, Debug)]
pub(super) struct LowPass {
    /// `[gain, gain_hf]` as last asked, and where the glide is.
    target: [f32; 2],
    current: [f32; 2],
    /// b0, b1, b2, a1, a2 for `current` at `rate`.
    coefficients: [f32; 5],
    rate: u32,
    state: [[f32; 2]; 2],
}
impl LowPass {
    pub(super) fn new(target: [f32; 2]) -> Self {
        Self {
            target,
            current: target,
            coefficients: [1.0, 0.0, 0.0, 0.0, 0.0],
            rate: 0,
            state: [[0.0; 2]; 2],
        }
    }
    pub(super) fn set(&mut self, target: [f32; 2]) {
        self.target = target;
    }
    /// It leaves the sound as it is.
    pub(super) fn open(&self) -> bool {
        self.target == [1.0; 2] && self.current == [1.0; 2]
    }
    fn shelf([gain, gain_hf]: [f32; 2], rate: u32) -> [f32; 5] {
        // -60 dB: a deeper shelf has no stable inverse to glide back through.
        let a = gain_hf.clamp(0.001, 1.0);
        let rate = rate as f32;
        let w = std::f32::consts::TAU * HF_REFERENCE.min(rate * 0.45) / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = 2.0 * a.sqrt() * sin * std::f32::consts::FRAC_1_SQRT_2;
        let a0 = (a + 1.0) - (a - 1.0) * cos + alpha;
        [
            gain * a * ((a + 1.0) + (a - 1.0) * cos + alpha) / a0,
            gain * -2.0 * a * ((a - 1.0) + (a + 1.0) * cos) / a0,
            gain * a * ((a + 1.0) + (a - 1.0) * cos - alpha) / a0,
            2.0 * ((a - 1.0) - (a + 1.0) * cos) / a0,
            ((a + 1.0) - (a - 1.0) * cos - alpha) / a0,
        ]
    }
    pub(super) fn run(&mut self, frames: &mut [[f32; 2]], rate: u32) {
        if self.rate != rate {
            self.rate = rate;
            self.coefficients = Self::shelf(self.current, rate);
        }
        for block in frames.chunks_mut(STEP) {
            let mut c = self.coefficients;
            let mut step = [0.0; 5];
            if self.current != self.target {
                glide(&mut self.current, &self.target, block.len(), rate);
                self.coefficients = Self::shelf(self.current, rate);
                for (step, (to, from)) in step.iter_mut().zip(self.coefficients.iter().zip(c)) {
                    *step = (to - from) / block.len() as f32;
                }
            }
            for frame in block {
                for (c, step) in c.iter_mut().zip(step) {
                    *c += step;
                }
                let [b0, b1, b2, a1, a2] = c;
                for (sample, s) in frame.iter_mut().zip(&mut self.state) {
                    let x = *sample;
                    let y = b0 * x + s[0];
                    s[0] = b1 * x - a1 * y + s[1];
                    s[1] = b2 * x - a2 * y;
                    *sample = y;
                }
            }
        }
        // A silent stretch would leave the state in slow denormal numbers.
        for s in self.state.iter_mut().flatten() {
            if s.abs() < 1e-20 {
                *s = 0.0;
            }
        }
    }
}

/// Moves `current` towards `target` by `frames` frames of the glide, landing on it at the end.
fn glide<const N: usize>(current: &mut [f32; N], target: &[f32; N], frames: usize, rate: u32) {
    let part = 1.0 - (-(frames as f32) / (GLIDE * rate as f32)).exp();
    for (current, target) in current.iter_mut().zip(target) {
        *current += (target - *current) * part;
        if (target - *current).abs() < 1e-5 {
            *current = *target;
        }
    }
}

const LINES: usize = 8;
/// The late reverb's delay lines in seconds at full density: no two share a period.
const LINE_SECONDS: [f32; LINES] = [
    0.0231, 0.0277, 0.0319, 0.0373, 0.0421, 0.0487, 0.0553, 0.0631,
];
/// The first reflections, four an ear (left, right, left...): seconds after the first at full
/// density, and gains whose squares add up to half an ear.
const EARLY_SECONDS: [f32; 8] = [0.0, 0.0, 0.0053, 0.0071, 0.0119, 0.0139, 0.0197, 0.0233];
const EARLY_GAINS: [f32; 8] = [0.42, 0.42, -0.36, 0.36, 0.32, -0.32, -0.30, -0.30];
/// Three all-pass filters in a row make the late reverb's input dense.
const DIFFUSER_SECONDS: [f32; 3] = [0.0037, 0.0059, 0.0083];
/// Signs of the lines at the input and at each ear: the ears' are orthogonal, so they differ.
const IN: [f32; LINES] = [1.0, 1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0];
const OUT: [[f32; LINES]; 2] = [
    [1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, -1.0],
    [1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0],
];
/// 1 / sqrt(LINES).
const UNIT: f32 = 0.353_553_4;

/// Everything of the settings that glides, in a row: the reflections' gain, the late reverb's, the
/// diffusers' feedback, then for each line the gains of one pass, of its low-passed signal and of
/// the signal itself, and the pole of that low-pass.
type Levels = [f32; 3 + 3 * LINES];
const EARLY: usize = 0;
const LATE: usize = 1;
const DIFFUSION: usize = 2;
const PASS: usize = 3;
const OPEN: usize = PASS + LINES;
const POLE: usize = OPEN + LINES;

fn levels(s: &Settings, rate: u32) -> Levels {
    // 60 dB down in `seconds` at one frequency: the gain of one pass through a line.
    let pass = |line: f32, seconds: f32| 0.001f32.powf(line / seconds);
    let mut seconds_hf = s.decay_time * s.decay_hf_ratio;
    if s.decay_hf_limit && s.air_absorption_gain_hf < 1.0 {
        let air = 0.001f32.ln() / (SPEED_OF_SOUND * s.air_absorption_gain_hf.ln());
        seconds_hf = seconds_hf.min(air);
    }
    let mut to = [0.0; 3 + 3 * LINES];
    let mut kept = 0.0;
    for (i, line) in LINE_SECONDS.iter().enumerate() {
        let line = line * scale(s);
        let gain = pass(line, s.decay_time);
        kept += gain * gain / LINES as f32;
        let gain_hf = pass(line, seconds_hf);
        [to[PASS + i], to[OPEN + i], to[POLE + i]] = if gain_hf <= gain {
            [gain, 0.0, damping(gain_hf / gain, rate)]
        } else {
            brightening(gain, gain_hf, rate)
        };
    }
    to[EARLY] = s.gain * s.reflections_gain;
    // The late reverb's whole energy, both ears together, is its gain squared whatever its decay:
    // over all their passes the lines give out `kept / (1 - kept)` of what came in.
    to[LATE] = s.gain * s.late_reverb_gain * (0.5 * (1.0 - kept) / kept).sqrt();
    to[DIFFUSION] = s.diffusion * 0.65;
    to
}
/// A less dense reverb has shorter lines: fewer resonances, more colour.
fn scale(s: &Settings) -> f32 {
    0.35 + 0.65 * s.density
}
/// The pole of the one-pole low-pass that leaves the bass alone and `gain` of 5000 Hz.
fn damping(gain: f32, rate: u32) -> f32 {
    let square = gain * gain;
    let a = 1.0 - square;
    if a.abs() < 1e-6 {
        return 0.0;
    }
    let b = 1.0 - square * (std::f32::consts::TAU * HF_REFERENCE / rate as f32).cos();
    (b - (b * b - a * a).max(0.0).sqrt()) / a
}

/// The same three for a treble that lasts longer than the rest, which no one-pole low-pass gives:
/// a shelf from `gain` in the bass up to `gain_hf` at 5000 Hz, everywhere below 1 as both are.
fn brightening(gain: f32, gain_hf: f32, rate: u32) -> [f32; 3] {
    let rate = rate as f32;
    let pole = (-std::f32::consts::TAU * SHELF_START / rate).exp();
    // The low-pass at 5000 Hz, `re + i im`; the top `h` solves |h (1 - low) + gain low| = gain_hf.
    let (sin, cos) = (std::f32::consts::TAU * HF_REFERENCE.min(rate * 0.45) / rate).sin_cos();
    let (x, y) = (1.0 - pole * cos, pole * sin);
    let scale = (1.0 - pole) / (x * x + y * y);
    let (re, im) = (x * scale, -y * scale);
    let a = (1.0 - re) * (1.0 - re) + im * im;
    let b = gain * (re - re * re - im * im);
    let c = gain * gain * (re * re + im * im) - gain_hf * gain_hf;
    let top = ((b * b - a * c).max(0.0).sqrt() - b) / a;
    [gain - top, top, pole]
}

/// Every delay in frames: the reflections, the late reverb's start and its lines. A moved one is
/// crossfaded, as a jump in a delay clicks.
#[derive(Clone, Copy, PartialEq)]
struct Taps {
    early: [usize; 8],
    late: usize,
    lines: [usize; LINES],
}
impl Taps {
    fn of(s: &Settings, rate: u32) -> Self {
        let frames = |seconds: f32| (seconds * rate as f32) as usize;
        let lines = LINE_SECONDS.map(|line| frames(line * scale(s)).max(1));
        Self {
            early: EARLY_SECONDS.map(|after| frames(s.reflections_delay + after * scale(s))),
            // The shortest line delays the late reverb too.
            late: frames(s.reflections_delay + s.late_reverb_delay).saturating_sub(lines[0]),
            lines,
        }
    }
}

/// The output's reverb: reflections tapped from a delay, then a feedback delay network whose lines
/// lose 60 dB in the decay time, the treble in its own.
pub(super) struct Reverb {
    pub(super) rate: u32,
    settings: Settings,
    /// Fading away, to be dropped once [`Reverb::over`].
    ending: bool,
    send: LowPass,
    levels: Levels,
    target: Levels,
    taps: Taps,
    /// The taps the settings ask for, taken once the last move is over.
    wanted: Taps,
    /// The taps being left, and how much of them is left (1 to 0).
    old: Taps,
    leaving: f32,
    at: usize,
    pre: Vec<f32>,
    diffusers: Vec<[f32; 3]>,
    lines: Vec<[f32; LINES]>,
    damped: [f32; LINES],
    /// Frames since anything louder than [`SILENCE`] went in or came out.
    quiet: usize,
    input: Vec<[f32; 2]>,
}
impl Reverb {
    /// A silent reverb for an output of `rate` frames a second, gliding in to `settings`.
    pub(super) fn new(rate: u32, settings: Settings) -> Self {
        let ring = |seconds: f32| ((seconds * rate as f32) as usize + 2).next_power_of_two();
        let taps = Taps::of(&settings, rate);
        let target = levels(&settings, rate);
        let mut start = target;
        (start[EARLY], start[LATE]) = (0.0, 0.0);
        Self {
            rate,
            settings,
            ending: false,
            send: LowPass::new(Self::filter(&settings)),
            levels: start,
            target,
            taps,
            wanted: taps,
            old: taps,
            leaving: 0.0,
            at: 0,
            // The longest delays of both starts, and the reflections' spread.
            pre: vec![0.0; ring(0.3 + 0.1 + 0.03)],
            diffusers: vec![[0.0; 3]; ring(DIFFUSER_SECONDS[2])],
            lines: vec![[0.0; LINES]; ring(LINE_SECONDS[LINES - 1])],
            damped: [0.0; LINES],
            quiet: usize::MAX,
            input: Vec::new(),
        }
    }
    /// The send's filter and the effect's own treble gain, as one.
    fn filter(s: &Settings) -> [f32; 2] {
        [s.send_gain, s.send_gain_hf * s.gain_hf]
    }
    /// New settings, or none: it fades away.
    pub(super) fn set(&mut self, settings: Option<Settings>) {
        self.ending = settings.is_none();
        if let Some(settings) = settings {
            self.settings = settings;
            self.send.set(Self::filter(&settings));
            self.target = levels(&settings, self.rate);
            self.wanted = Taps::of(&settings, self.rate);
        } else {
            (self.target[EARLY], self.target[LATE]) = (0.0, 0.0);
        }
    }
    /// The same reverb, silent, for an output of another rate.
    pub(super) fn at_rate(&self, rate: u32) -> Self {
        let mut reverb = Self::new(rate, self.settings);
        if self.ending {
            reverb.set(None);
        }
        reverb
    }
    /// Asked to end and silent.
    pub(super) fn over(&self) -> bool {
        self.ending && (self.idle() || self.levels[EARLY].max(self.levels[LATE]) < 1e-4)
    }
    /// Nothing rings: with no sound going in, there is nothing to work out.
    pub(super) fn idle(&self) -> bool {
        self.quiet > self.pre.len() + self.lines.len()
    }
    /// How loud a sound of gain 1 goes in from `distance` blocks away, `linear` its range: its
    /// fade times the room's rolloff (`AL_ROOM_ROLLOFF_FACTOR`), and the decay the reverb has
    /// had by the time it has travelled that far (`AL_AUXILIARY_SEND_FILTER_GAIN_AUTO`).
    pub(super) fn heard_from(&self, distance: f32, linear: Option<f32>) -> f32 {
        let rolloff = linear.filter(|max| *max > 0.0).map_or(1.0, |max| {
            (1.0 - self.settings.room_rolloff * distance.min(max) / max).max(0.0)
        });
        rolloff * 0.001f32.powf(distance / (SPEED_OF_SOUND * self.settings.decay_time))
    }
    /// Adds the reverb of `input`, a frame each, to `out` (`channels` to a frame).
    pub(super) fn run(&mut self, input: &[f32], out: &mut [f32], channels: usize) {
        if self.idle() && input.iter().all(|x| x.abs() < SILENCE) {
            return;
        }
        let mut frames = std::mem::take(&mut self.input);
        frames.clear();
        frames.extend(input.iter().map(|x| [*x, 0.0]));
        self.send.run(&mut frames, self.rate);
        let part = 1.0 - (-1.0 / (GLIDE * self.rate as f32)).exp();
        let moving = self.levels != self.target;
        for ([x, _], out) in frames.iter().zip(out.chunks_mut(channels)) {
            if moving {
                for (level, target) in self.levels.iter_mut().zip(self.target) {
                    *level += (target - *level) * part;
                }
            }
            if self.leaving > 0.0 {
                self.leaving = (self.leaving - part).max(0.0);
            } else if self.wanted != self.taps {
                self.old = std::mem::replace(&mut self.taps, self.wanted);
                self.leaving = 1.0;
            }
            let [left, right] = self.frame(*x);
            if x.abs().max(left.abs()).max(right.abs()) > SILENCE {
                self.quiet = 0;
            } else {
                self.quiet = self.quiet.saturating_add(1);
            }
            if let [l, r, ..] = out {
                *l += left;
                *r += right;
            } else {
                out[0] += left + right;
            }
        }
        if moving
            && self
                .levels
                .iter()
                .zip(&self.target)
                .all(|(a, b)| (a - b).abs() < 1e-6)
        {
            self.levels = self.target;
        }
        self.input = frames;
    }
    fn frame(&mut self, x: f32) -> [f32; 2] {
        let at = self.at;
        self.at = at.wrapping_add(1);
        let (levels, taps, old, leaving) = (&self.levels, &self.taps, &self.old, self.leaving);
        // `read` at a tap, crossfaded from where it was.
        let tap = |read: &dyn Fn(usize) -> f32, to: usize, from: usize| {
            if leaving > 0.0 {
                read(to) * (1.0 - leaving) + read(from) * leaving
            } else {
                read(to)
            }
        };
        let mask = self.pre.len() - 1;
        self.pre[at & mask] = x;
        let pre = &self.pre;
        let read = |delay: usize| pre[at.wrapping_sub(delay) & mask];
        let mut ears = [0.0; 2];
        for i in 0..8 {
            ears[i & 1] += tap(&read, taps.early[i], old.early[i]) * EARLY_GAINS[i];
        }
        ears = ears.map(|e| e * levels[EARLY]);
        let mut dense = tap(&read, taps.late, old.late);
        let mask = self.diffusers.len() - 1;
        for (i, seconds) in DIFFUSER_SECONDS.iter().enumerate() {
            let delay = (seconds * self.rate as f32) as usize;
            let held = self.diffusers[at.wrapping_sub(delay) & mask][i];
            let fed = dense + held * levels[DIFFUSION];
            self.diffusers[at & mask][i] = fed;
            dense = held - fed * levels[DIFFUSION];
        }
        let mask = self.lines.len() - 1;
        let lines = &self.lines;
        let mut s = [0.0; LINES];
        for i in 0..LINES {
            let read = |delay: usize| lines[at.wrapping_sub(delay) & mask][i];
            let line = tap(&read, taps.lines[i], old.lines[i]);
            self.damped[i] += (line - self.damped[i]) * (1.0 - levels[POLE + i]);
            s[i] = self.damped[i] * levels[PASS + i] + line * levels[OPEN + i];
        }
        for (ear, signs) in ears.iter_mut().zip(OUT) {
            *ear += s.iter().zip(signs).map(|(s, sign)| s * sign).sum::<f32>() * levels[LATE];
        }
        // A Hadamard matrix spreads each line over all of them and keeps their energy.
        for half in [1, 2, 4] {
            for i in (0..LINES).filter(|i| i & half == 0) {
                (s[i], s[i + half]) = (s[i] + s[i + half], s[i] - s[i + half]);
            }
        }
        for i in 0..LINES {
            self.lines[at & mask][i] = (s[i] + dense * IN[i]) * UNIT;
        }
        ears
    }
}
/// Whether every value is in EFX's own range for it.
pub(super) fn valid(s: &Settings) -> bool {
    [
        (s.gain, 0.0, 1.0),
        (s.gain_hf, 0.0, 1.0),
        (s.density, 0.0, 1.0),
        (s.diffusion, 0.0, 1.0),
        (s.decay_time, 0.1, 20.0),
        (s.decay_hf_ratio, 0.1, 2.0),
        (s.reflections_gain, 0.0, 3.16),
        (s.reflections_delay, 0.0, 0.3),
        (s.late_reverb_gain, 0.0, 10.0),
        (s.late_reverb_delay, 0.0, 0.1),
        (s.air_absorption_gain_hf, 0.892, 1.0),
        (s.room_rolloff, 0.0, 10.0),
        (s.send_gain, 0.0, 1.0),
        (s.send_gain_hf, 0.0, 1.0),
    ]
    .iter()
    .all(|(value, low, high)| (*low..=*high).contains(value))
}
