//! Portrait touch keyboard. Geometry measured at 450 × 800 on Lumia 950.
use super::*;
pub const HEIGHT: f32 = 262.;

/// The 151–153 s drag has whole logical-unit displacements. Round the
/// total displacement from the grab, never each individual move. Keep
/// any fractional viewport boundary reachable on the last step.
pub fn drag_lift(initial: f32, down_y: f32, y: f32, available: f32) -> f32 {
    (initial + (down_y - y).round()).clamp(0., (available - HEIGHT).max(0.))
}

/// Space highlights at 150.267 s, then the reposition frame appears at
/// 150.667 s in the 15 fps Lumia recording.
pub const REPOSITION_MS: f64 = 400.;

/// Backspace follows the contact clock, independent of the display rate.
/// The delay and repeat period are estimates. Consume ticks through the
/// release time, including when pointer-up is the first frame after a pause.
#[derive(Default, Debug)]
pub struct BackspaceHold {
    next: Option<f64>,
    consumed: bool,
}
impl BackspaceHold {
    pub fn enter(&mut self, now: f64) {
        self.next = Some(now + 450.);
    }
    pub fn leave(&mut self) {
        self.next = None;
    }
    /// Schedule one wake instead of repainting between repeat ticks.
    pub fn remaining(&self, now: f64) -> Option<f64> {
        self.next.map(|at| (at - now).max(0.))
    }
    pub fn consumed(&self) -> bool {
        self.consumed
    }
    /// Stop at the start of the field so holding the key there doesn't
    /// perpetually restart the caret blink.
    pub fn tick(&mut self, now: f64, at_start: bool) -> Option<f64> {
        let next = self.next?;
        if !motion::reached(now, next) {
            return None;
        }
        self.consumed = true;
        if at_start {
            self.leave();
            return None;
        }
        self.next = Some(next + 65.);
        Some(next)
    }
}

/// At 151.133 s the focused field moves into the newly exposed space.
/// On the way down it stays behind the pane until docking at 152.933 s.
/// Keeping the side latched avoids flicker near the field-height threshold.
#[derive(Default, Debug, Clone, Copy)]
pub struct FieldPlacement {
    below: bool,
    docked_at: Option<f64>,
    switched_at: Option<f64>,
}
impl FieldPlacement {
    /// During a continuous drag the pane reaches the dock one camera
    /// interval before the field crosses back above it (152.867 s).
    pub fn drag(&mut self, lift: f32, field_height: f32, now: f64) {
        if self.below && lift <= 0. {
            let at = *self.docked_at.get_or_insert(now);
            if now - at + 0.001 < 1000. / 15. {
                return;
            }
        }
        let previous = self.below;
        self.place(lift, field_height);
        if self.below != previous {
            self.switched_at = Some(now);
        }
    }
    /// The blue feedback tab follows the editor one projected frame
    /// later in both directions (frames 45 and 72 from 148.2 seconds).
    pub fn feedback_pending(self, now: f64) -> bool {
        self.switched_at
            .is_some_and(|at| now - at + 0.001 < 1000. / 15.)
    }
    pub fn feedback_shift(self, reveal: &Reveal, now: f64) -> f32 {
        if !self.feedback_pending(now) {
            return 0.;
        }
        let distance = reveal.field_lift(now);
        if self.below { -distance } else { distance }
    }
    pub fn docking(&self) -> bool {
        self.docked_at.is_some()
    }
    pub fn update(&mut self, lift: f32, field_height: f32) {
        self.switched_at = None;
        self.place(lift, field_height);
    }
    fn place(&mut self, lift: f32, field_height: f32) {
        self.docked_at = None;
        if lift <= 0. {
            self.below = false;
        } else if lift >= field_height {
            self.below = true;
        }
    }
    pub fn offset(self, reveal: &Reveal, now: f64) -> f32 {
        if self.below {
            0.
        } else {
            reveal.field_lift(now)
        }
    }
}
/// Emoji glyphs are optional. Hosts can supply their own local atlas.
pub type GlyphProvider = fn(Key, bool) -> Option<Image>;
/// Key and magnified popup can use different optical sizes. The popup
/// preserves the released character through a one-shot Shift change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Legend {
    Key(char),
    Preview(char),
    /// Space label and arrows, including the normal or pressed ink weight.
    Language {
        british: bool,
    },
}
/// Optional local ink masks at 450 px projection scale. The second
/// argument requests light ink. Return None to use normal text rendering.
pub type LegendProvider = fn(Legend, bool) -> Option<Image>;

/// The flag requests light ink. A pressed suggestion uses accent text.
pub type PredictionProvider = fn(&str, bool) -> Option<Image>;

const FACE_PITCH: f32 = 47.;

/// B, G and Y previews are 54 × 73 pixels at 450 × 800. The popup sits
/// above the key with a narrow gap and stays inside the keyboard width.
pub fn preview_bounds(pane: Rect, key: Rect) -> Rect {
    let width = 43.2_f32.min(pane.width);
    let x = (key.x + (key.width - width) * 0.5).clamp(pane.x, pane.x + pane.width - width);
    rect(x, key.y - 60., width, 58.4)
}
/// Estimated stationary hold. The recording establishes preview geometry
/// and direct key-to-key sliding, but does not show the accent chooser.
pub const ALTERNATE_HOLD_MS: f64 = 500.;
#[derive(Clone, Copy, Debug)]
pub struct Alternates {
    row: Rect,
    key: Rect,
    choices: &'static str,
    base: usize,
    letter: char,
    selected: Option<usize>,
    opens: f64,
}
impl Alternates {
    pub fn begin(letter: char, key: Rect, pane: Rect, now: f64) -> Option<Self> {
        let choices = match letter.to_ascii_lowercase() {
            'a' => "áàâäãåæā",
            'c' => "çćč",
            'e' => "éèêëēėę",
            'i' => "íìîïī",
            'n' => "ñń",
            'o' => "óòôöõøœō",
            's' => "šśş",
            'u' => "úùûüū",
            'y' => "ýÿ",
            'z' => "žźż",
            _ => return None,
        };
        let n = choices.chars().count() + 1;
        let preview = preview_bounds(pane, key);
        let width = (pane.width / n as f32).min(preview.width);
        let center = key.x + key.width * 0.5;
        let x = (center - width * (n / 2) as f32 - width * 0.5)
            .clamp(pane.x, pane.x + (pane.width - width * n as f32).max(0.));
        let base = (((center - x) / width) as usize).min(n - 1);
        let row = rect(x, preview.y.max(0.), width * n as f32, preview.height);
        Some(Self {
            row,
            key,
            choices,
            base,
            letter,
            selected: Some(base),
            opens: now + ALTERNATE_HOLD_MS,
        })
    }
    fn count(self) -> usize {
        self.choices.chars().count() + 1
    }
    fn character(self, i: usize) -> char {
        if i == self.base {
            return self.letter;
        }
        let c = self
            .choices
            .chars()
            .nth(i - usize::from(i > self.base))
            .unwrap();
        if self.letter.is_uppercase() {
            c.to_uppercase().next().unwrap_or(c)
        } else {
            c
        }
    }
    pub fn remaining(self, now: f64) -> Option<f64> {
        (!motion::reached(now, self.opens)).then_some(self.opens - now)
    }
    pub fn track(&mut self, p: [f32; 2]) {
        let [x, y] = p;
        let width = self.row.width / self.count() as f32;
        self.selected = if self.key.contains(p) {
            Some(self.base)
        } else if y >= self.row.y - 12.
            && y <= self.key.y + self.key.height + 12.
            && x >= self.row.x
            && x < self.row.x + self.row.width
        {
            Some((((x - self.row.x) / width) as usize).min(self.count() - 1))
        } else {
            None
        };
    }
    pub fn selection(self) -> Option<char> {
        self.selected.map(|i| self.character(i))
    }
}

/// Vertical keyboard motion. The recorded dismissal at 169 s has two
/// moving edges: the first key row and the top of the suggestion strip.
#[derive(Default, Debug)]
pub struct Reveal {
    opening: bool,
    search: bool,
    dismiss_search: bool,
    field_from: f32,
    highlight_from: f32,
    progress: motion::Track,
    initial: [f32; 2],
}
impl Reveal {
    pub fn snap(&mut self, visible: bool) {
        self.opening = visible;
        self.search = false;
        self.dismiss_search = false;
        self.field_from = if visible { HEIGHT } else { 0. };
        self.highlight_from = if visible { 1. } else { 0. };
        self.initial = [if visible { 1. } else { 0. }, 0.];
        self.progress.snap(0.);
    }
    pub fn update(&mut self, visible: bool, now: f64, earliest: f64, reduced: bool) {
        self.transition(visible, now, earliest, reduced, false)
    }
    /// Search highlights the input before admitting the first keyboard row.
    pub fn update_search(&mut self, visible: bool, now: f64, earliest: f64, reduced: bool) {
        self.transition(visible, now, earliest, reduced, true)
    }
    fn transition(&mut self, visible: bool, now: f64, earliest: f64, reduced: bool, search: bool) {
        if reduced {
            self.snap(visible);
        } else if visible != self.opening {
            self.field_from = self.field_lift(now);
            self.highlight_from = self.result_highlight(now);
            self.initial = self.sample(now);
            if self.initial[0] == 0. {
                self.initial[1] = 0.;
            }
            // A settled Search keyboard has already moved one capture
            // pixel on the frame where focus clears (169.000 s).
            // Preserve fractional positions on interrupted transitions.
            self.dismiss_search = search && !visible && self.initial == [1., 0.];
            self.opening = visible;
            self.progress.snap(0.);
            self.search = visible && search && self.initial[0] == 0.;
            if self.search {
                self.progress.to(
                    1.,
                    now.max(earliest),
                    1000. / 3.,
                    crate::timing::Easing::Linear,
                );
            } else if visible {
                self.progress
                    .to(1., now.max(earliest), motion::ENTER, motion::IN);
            } else {
                self.progress
                    .to(1., now, 1000. / 3., crate::timing::Easing::Linear);
            }
        }
    }
    pub fn dismissing_search(&self, now: f64) -> bool {
        self.dismiss_search && self.active(now)
    }
    pub fn active(&self, now: f64) -> bool {
        self.progress.active(now)
    }

    /// The search field relocates while covered by the rising keyboard.
    /// It reaches its final position ahead of the rows at 131.60 s.
    pub fn field_lift(&self, now: f64) -> f32 {
        if self.search {
            let frame = self.progress.value(now) * 5.;
            HEIGHT * (frame - 1.).clamp(0., 1.)
        } else {
            let t = self.progress.value(now);
            if self.opening {
                self.field_from + (HEIGHT - self.field_from) * t
            } else {
                // In the 169 s dismissal the field moves behind the keyboard
                // within one frame, then reappears at the bottom as it clears.
                self.field_from * (1. - (t * 5.).min(1.))
            }
        }
    }

    /// The blue tab waits at its focused position for two more frames
    /// after the editor drops. Then it is covered by the closing pane.
    pub fn feedback_drop(&self, now: f64) -> f32 {
        if self.opening || self.field_from == 0. {
            return 0.;
        }
        let remaining = (3. - 5. * self.progress.value(now)).clamp(0., 1.);
        (self.field_from + 4.) * remaining - self.field_lift(now)
    }
    /// The selection stays visible for two frames after Back.
    pub fn result_highlight(&self, now: f64) -> f32 {
        let t = self.progress.value(now);
        if self.opening {
            self.highlight_from + (1. - self.highlight_from) * t
        } else {
            self.highlight_from * (3. - 5. * t).clamp(0., 1.)
        }
    }

    /// Fraction of keyboard height visible and suggestion strip inset in phone units.
    pub fn sample(&self, now: f64) -> [f32; 2] {
        let t = self.progress.value(now);
        let [height, inset] = self.initial;
        if self.opening && !self.search {
            return [height + (1. - height) * t, inset * (1. - t)];
        }
        // 450 × 800 capture at 15 fps. Interpolate the five intervals
        // continuously, retaining position when a dismissal is interrupted.
        let frame = t * 5.;
        let i = (frame as usize).min(4);
        let lerp = |a: [f32; 6]| a[i] + (a[i + 1] - a[i]) * (frame - i as f32);
        if self.search {
            // At 131.53–131.80 s the first row is 118, 31, 13 and 2
            // pixels below rest. The suggestion strip expands separately.
            let drop = lerp([327.5, 118., 31., 13., 2., 0.]);
            return [1. - drop / 327.5, lerp([45., 22., 6., 2., 0., 0.]) * 0.8];
        }
        if self.dismiss_search {
            // Key row and clipping edge are independent. Offsets in
            // 450-wide recording pixels relative to the focused pane.
            let drop = lerp([1., 9., 24., 59., 175., 327.5]);
            let clip = lerp([1., 6., 15., 37., 55., 56.25]);
            return [1. - drop / 327.5, clip * 0.8];
        }
        let travel = lerp([0., 8., 23., 58., 174., 327.5]) / 327.5;
        let collapse = lerp([0., 5., 14., 36., 53., 56.25]) / 56.25;
        [height * (1. - travel), inset + (45. - inset) * collapse]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Char(char),
    Shift,
    Delete,
    Symbols,
    NumberPad,
    Faces,
    Enter,
    Word(usize),
    Category(usize),
    Emoticon(&'static str),
    Cursor,
    Up,
    Down,
    Left,
    Right,
}
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Layout {
    #[default]
    Letters,
    Symbols,
    PhoneNumber,
    Faces,
}

/// The recipient scope adds a direct number switch without losing the name.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum InputScope {
    #[default]
    Text,
    SmsAddress,
}
/// Horizontal Space strokes in multiple_recording.mp4, 153–155.5 s.
/// The caption vanishes while the key stays pressed. Releasing swaps
/// the layout and fades in its new caption. Cancellation restores it.
/// Space caption contrast in multiple_recording.mp4, 153–155.5 s.
/// The first motion samples occur between camera frames. Interpolate
/// from the current opacity so an interrupted swipe never flashes.
#[derive(Debug, Default)]
pub struct Language {
    british: bool,
    swiping: bool,
    fade: Option<CaptionFade>,
}

#[derive(Debug)]
struct CaptionFade {
    start: f64,
    from: f32,
    // Coverage in percent and x displacement in capture pixels.
    samples: &'static [(u8, i8)],
    start_x: f32,
    first_interval: f32,
}
impl CaptionFade {
    fn frame(&self, now: f64) -> f32 {
        let f = ((now - self.start) * 0.015).max(0.) as f32;
        if f < self.first_interval {
            f / self.first_interval
        } else {
            1. + f - self.first_interval
        }
    }
    fn sample(&self, now: f64) -> (f32, f32) {
        let f = self.frame(now);
        let i = (f as usize).min(self.samples.len() - 2);
        let (a, x) = self.samples[i];
        let (b, y) = self.samples[i + 1];
        let t = (f - i as f32).min(1.);
        let opacity = (a as f32 + (b as f32 - a as f32) * t) / 100.;
        let first = self.samples[0];
        let last = *self.samples.last().unwrap();
        let end = last.0 as f32 / 100.;
        let remaining = (opacity - end) / (first.0 as f32 / 100. - end);
        let dx = x as f32 + (y as f32 - x as f32) * t;
        let progress = (dx - first.1 as f32) / (last.1 - first.1) as f32;
        if f == 0. {
            return (self.from, self.start_x);
        }
        // Preserve the sampled position and brightness on cancellation
        // or a new contact before the previous entry has completed.
        (
            end + (self.from - end) * remaining,
            self.start_x + (last.1 as f32 * 0.8 - self.start_x) * progress,
        )
    }
}
impl Language {
    pub fn caption(&self) -> &'static str {
        if self.british { "ENG (GB)" } else { "ENG (US)" }
    }
    pub fn british(&self) -> bool {
        self.british
    }
    /// Both observed swipes move the outgoing caption left and enter
    /// from the right. The grab handle and key hit area stay stationary.
    pub fn presentation(&self, now: f64) -> (f32, f32) {
        self.fade
            .as_ref()
            .map_or((if self.swiping { 0. } else { 1. }, 0.), |f| f.sample(now))
    }
    pub fn alpha(&self, now: f64) -> f32 {
        self.presentation(now).0
    }
    pub fn active(&self, now: f64) -> bool {
        self.fade
            .as_ref()
            .is_some_and(|f| f.frame(now) < (f.samples.len() - 1) as f32)
    }
    pub fn begin(&mut self, now: f64, reduced: bool) {
        if self.swiping {
            return;
        }
        let (from, start_x) = self.presentation(now);
        self.swiping = true;
        let (samples, first_interval): (&[(u8, i8)], f32) = if self.british {
            (
                &[
                    (100, 0),
                    (89, -3),
                    (48, -11),
                    (19, -17),
                    (11, -23),
                    (4, -28),
                    (1, -28),
                    (0, -31),
                ],
                0.5,
            )
        } else {
            (
                &[
                    (100, 0),
                    (88, -3),
                    (58, -8),
                    (34, -14),
                    (15, -20),
                    (4, -25),
                    (0, -31),
                ],
                0.3,
            )
        };
        self.fade = (!reduced).then_some(CaptionFade {
            start: now,
            from,
            samples,
            first_interval,
            start_x,
        });
    }
    pub fn finish(&mut self, commit: bool, now: f64, reduced: bool) {
        if !self.swiping {
            return;
        }
        let (current, current_x) = self.presentation(now);
        self.swiping = false;
        if commit {
            self.british = !self.british
        }
        let samples: &[(u8, i8)] = if self.british {
            &[
                (0, 31),
                (8, 25),
                (15, 20),
                (32, 14),
                (58, 8),
                (71, 5),
                (86, 2),
                (100, 0),
            ]
        } else {
            &[
                (8, 25),
                (11, 20),
                (33, 14),
                (57, 8),
                (84, 3),
                (98, 0),
                (100, 0),
            ]
        };
        let from = if commit {
            samples[0].0 as f32 / 100.
        } else {
            current
        };
        self.fade = (!reduced).then_some(CaptionFade {
            start: now,
            from,
            samples,
            start_x: if commit {
                samples[0].1 as f32 * 0.8
            } else {
                current_x
            },
            first_interval: 1.,
        });
    }
    pub fn settle(&mut self) {
        self.fade = None;
    }
}

/// Short cursor gestures in multiple_recording.mp4, 161.4–164.9 s.
/// The pad contracts on release. The selected chevron continues to
/// travel on its own and clears about half a second later.
#[derive(Debug)]
struct Flick {
    key: Key,
    released: f64,
    travel: f32,
}
// Contrast builds later than radius. The first projections are faint,
// and the last part of the expansion carries most of the color change.
fn tip_contrast(travel: f32) -> f32 {
    travel.powf(3.5 - ((travel - 0.6) * 10.).clamp(0., 1.))
}
impl Flick {
    fn contrast(&self, travel: f32) -> f32 {
        if travel >= 1. {
            return 1.;
        }
        let phase = ((travel - self.travel) / (1. - self.travel))
            .clamp(0., 1.)
            .powf(2. / 3.);
        // At 163.6 seconds the lifted arrow stays translucent until
        // it reaches the rim. Later lifts brighten throughout the glide.
        let slow = 0.46 * phase + 0.54 * phase.powi(10);
        let fast = phase.powf(1.7);
        let mix = ((self.travel - 0.57) / 0.05).clamp(0., 1.);
        let start = tip_contrast(self.travel);
        start + (1. - start) * (slow + mix * (fast - slow))
    }
    fn sample(&self, now: f64) -> Option<f32> {
        let age = ((now - self.released) * 0.015) as f32;
        if !(0.0..8.).contains(&(age + 0.00001)) {
            return None;
        }
        // Early lifts coast out from the hub more slowly. At 163.6 s
        // the arrow is still travelling three samples after the lift.
        // Interpolate between that stroke and the two faster releases.
        let duration = (3.85 - (self.travel - 0.57) * 32.).clamp(2.35, 4.);
        let duration = duration.min(((1. - self.travel) / 0.1).max(0.01));
        let phase = (age / duration).clamp(0., 1.);
        Some(self.travel + (1. - self.travel) * phase.powf(1.5))
    }
}
const REVERSE_DELAY: f64 = 445.;
// During the earlier 158–160 s crossing the cursor has already moved.
// The returning shaft then starts roughly two samples sooner.
const STEPPED_REVERSE_DELAY: f64 = REVERSE_DELAY - 2000. / 15.;
const STROKE_MS: f64 = 666.;
#[derive(Debug)]
struct PadRepeat {
    due: f64,
    first: bool,
    preview: bool,
}

#[derive(Default, Debug)]
struct CursorTrail {
    partial: bool,
    reversed: bool,
    growth: motion::Track,
    opacity: motion::Track,
    held: bool,
}
impl CursorTrail {
    fn update(&mut self, held: bool, now: f64, reduced: bool, delay: f64, pad_down: bool) {
        use crate::timing::Easing::Linear;
        if reduced {
            self.partial = false;
            let value = if held { 1. } else { 0. };
            self.growth.snap(value);
            self.opacity.snap(value);
        } else if held != self.held {
            if held {
                self.partial = false;
                self.reversed = delay > 0.;
                self.growth.snap(0.);
                // The second stroke starts later during a direction change.
                self.growth.to(1., now + delay, STROKE_MS as f32, Linear);
                self.opacity.snap(1.);
            } else {
                let progress = self.growth.value(now);
                self.growth.snap(progress);
                if pad_down && (0.5..0.999).contains(&progress) {
                    // In the 156.8 s hub crossing the short shaft spreads
                    // across the radius at low contrast. It remains visible
                    // behind the neutral arrow for three samples, then fades.
                    self.partial = true;
                    self.growth.to(1., now, 1000. / 15., Linear);
                    self.opacity.snap(0.24);
                    self.opacity.to(0., now + 280., 270., Linear);
                } else {
                    self.opacity.to(
                        0.,
                        now,
                        if self.growth.value(now) >= 0.999 {
                            // Crossing back over an already reversed stroke
                            // clears the shaft in seven samples at 160.73 s.
                            if pad_down && self.reversed {
                                480.
                            } else {
                                600.
                            }
                        } else {
                            66.
                        },
                        // Contrast returns on lift. Under a still-dimmed pad the
                        // outgoing stroke stays brighter through the crossover.
                        crate::timing::Easing::Cubic(if pad_down && self.reversed {
                            [0.33, 0.35, 0.68, 0.62]
                        } else if pad_down {
                            [0.33, 0.21, 0.72, 0.54]
                        } else {
                            [0.23, 0.39, 0.80, 0.60]
                        }),
                    );
                }
            }
        }
        self.held = held;
    }
    fn sample(&self, now: f64) -> (f32, f32) {
        // Radii in projection pixels from the 165 s sample, frames 12–17.
        let t = (self.growth.value(now) * 10. - 5.).clamp(0., 5.);
        let i = (t as usize).min(4);
        let radius = [0., 14., 23., 31., 39., 50.];
        let length = radius[i] + (radius[i + 1] - radius[i]) * (t - i as f32);
        (length * 0.8, self.opacity.value(now))
    }
}

#[derive(Default, Debug)]
pub struct Keyboard {
    pub alternates: Option<Alternates>,
    pub language: Language,
    pub layout: Layout,
    pub scope: InputScope,
    pub upper: bool,
    pub locked: bool,
    category: usize,
    second_symbols: bool,
    pub glyph: Option<GlyphProvider>,
    pub legend: Option<LegendProvider>,
    /// Optional word artwork in projection pixels. Return None for normal text.
    pub prediction: Option<PredictionProvider>,
    face_offset: f32,
    recent: Vec<char>,
    pub light: bool,
    /// Full-width pane lifted away from its dock. Key faces remain solid
    /// while the editor and feedback tab show through the separators.
    pub lifted: bool,
    /// The closing Search pane gains one capture pixel of separation
    /// above the space bar as it detaches from the navigation bar.
    pub dismissing_search: bool,
    pub cursor: motion::Track,
    dim: motion::Track,
    stem: [CursorTrail; 4],
    flick: Option<Flick>,
    pad_start: Option<f64>,
    pad_repeat: Option<PadRepeat>,
    pub direction: Option<Key>,
    direction_start: Option<f64>,
    moved_in_contact: bool,
    tip: Option<Key>,
    pub now: f64,
    last_shift: Option<f64>,
    released: Option<(char, f64)>,
    reposition_end: Option<f64>,
    space_until: Option<f64>,
}
/// Text emoticons in column order for hosts providing a glyph atlas.
pub const TEXT_FACES: [&str; 32] = [
    ";)", ":)", ":/", ":|", ":(", ":'(", ":D", ":P", "<3", ":S", ":-(", "):", ";-)", ":-)", ":-o",
    ":-S", ":-\\", ":-/", "(:", ";D", ";P", ";S", ";O)", ":-()", ":]", ";]", ":-]", ":[", ";(",
    "^_^", "o_O", ":3",
];
const FACES: [&str; 6] = [
    "😬😁😹🤣😀😄😅😆😉😊😋😎😍😘😗😙😚☺🙂🤗🤩🤔🤨😐😑😶🙄😏😣😥😮🤐",
    "👋👍👎👏👌✌✋🙏👀👂👃💪👊👆👇👈👉👤👥👑👓👒👕👖👗👞👟👠👢👣💼🎓",
    "🎈🎁🎂🎉🎊🎵🎶🎤🎸🎺🎹🎻🎯🎮🎲🏀⚽🏈🎾🎳🎿🏆🏁⭐✨☀☁⚡☔❄🌙🌈",
    "🍕🍔🍟🌭🍿🥓🥚🥞🍳🍞🥐🥨🥖🧀🥗🌯🥪🌮🥙🥫🍖🍗🥩🍠🥟🍤🥡🍱🍛🍙🍚🍣",
    "🚗🚕🚙🚌🚎🚑🚒🚓🚚🚲🚂🚄🚅🚆🚇🚉✈🚀🚁⛵⚓🚢🏠🏡🏢🏣🏥🏦🏨🏪🏫🏬",
    "♥♡❤💙💚💛💜💔💕💞💓💖💗💘💝💟☮✝☯♠♣♦★☆✓✕⚠☑✉☎⚙∞",
];
impl Keyboard {
    /// The one-shot Shift release in multiple_recording at 149.6 s
    /// leaves an uppercase preview over a lowercase key for one sample.
    pub fn release_letter(&mut self, key: Key, now: f64) {
        self.released = match key {
            Key::Char(c)
                if c.is_ascii_uppercase() && !self.upper && self.layout == Layout::Letters =>
            {
                Some((c, now))
            }
            _ => None,
        };
    }

    /// At 153.133 s the border is gone while Space retains its accent
    /// through the last sample. This is feedback only, never a typed space.
    pub fn end_reposition(&mut self, now: f64) {
        self.reposition_end = Some(now);
        self.release_space(now, false);
    }

    /// The accent outlasts insertion by one sample, or two samples
    /// when the period shortcut also changes the letter case.
    pub fn release_space(&mut self, now: f64, period: bool) {
        self.space_until = Some(now + if period { 2000. / 15. } else { 1000. / 15. });
    }

    /// If release falls in a dark blink, Space loses its accent on the
    /// next frame and the insertion bar returns one frame later.
    pub fn caret_resume_delay(&self, now: f64) -> Option<f64> {
        let remaining = self.reposition_end? + 2000. / 15. - now;
        (remaining > 0.001).then_some(remaining)
    }
    pub fn space_echo(&self, now: f64) -> bool {
        self.space_until.is_some_and(|end| now + 0.001 < end)
    }

    /// The release at 153.133 s occurs during a dark blink. After the
    /// two-frame delay, the bar lights for the usual nine drag samples.
    /// The language swipe leaves it dark until the original drag clock
    /// reaches its next lit interval (153.933 s), then the edit clock resumes.
    pub fn docked_caret(&self, now: f64, drag_started: f64) -> Option<(bool, f64)> {
        let end = self.reposition_end?;
        let (lit, remaining) = reposition_caret(end - drag_started);
        if lit {
            return None;
        }
        if let Some(wait) = self.caret_resume_delay(now) {
            return Some((false, wait));
        }
        let resume = end + remaining;
        let off = end + (2. + 9.) * 1000. / 15.;
        if !motion::reached(now, resume) {
            return if motion::reached(now, off) {
                Some((false, resume - now))
            } else {
                Some((true, off.min(resume) - now))
            };
        }
        Some(caret_phase(now - resume))
    }

    /// A second Space contact clears its key echo, but a sideways
    /// language gesture does not enter text or reset the drag blink.
    pub fn begin_contact(&mut self, space: bool) {
        if !space {
            self.reposition_end = None;
        }
        self.space_until = None;
        self.released = None;
    }

    /// Drop pointer and release feedback on viewport changes. Keep the
    /// committed layout, language, Shift state and recent emoji.
    pub fn cancel_gesture(&mut self, now: f64) {
        self.language.finish(false, now, true);
        self.language.settle();
        self.alternates = None;
        self.update_pad(false, now, true);
        self.clear_preview();
    }

    pub fn clear_preview(&mut self) {
        self.begin_contact(false);
    }

    pub fn release_frame(&self, now: f64) -> Option<(char, u8)> {
        let (letter, start) = self.released?;
        let frame = ((now - start) * 0.015 + 0.00001).floor();
        (0.0..2.0).contains(&frame).then_some((letter, frame as u8))
    }

    /// Retain the last emoji page and local history across edit sessions.
    pub fn reset_input(&mut self, upper: bool) {
        *self = Self {
            glyph: self.glyph,
            category: self.category,
            language: Language {
                british: self.language.british(),
                ..Language::default()
            },
            recent: std::mem::take(&mut self.recent),
            upper,
            light: self.light,
            ..Self::default()
        };
    }
    pub fn pad_extended(&self, now: f64) -> bool {
        self.stem
            .iter()
            .any(|a| a.held && a.growth.value(now) >= 0.999)
    }
    /// Notify the pad after an actual insertion-point move. Repeat
    /// deadlines at a text boundary do not count as successful steps.
    pub fn commit_pad_step(&mut self) {
        self.moved_in_contact = true;
    }
    fn reverse_delay(&self, now: f64) -> f64 {
        if !self
            .stem
            .iter()
            .any(|a| !a.partial && a.opacity.value(now) > 0. && a.growth.value(now) >= 0.999)
        {
            0.
        } else if self.moved_in_contact {
            STEPPED_REVERSE_DELAY
        } else {
            REVERSE_DELAY
        }
    }
    /// The projected chevron leads the caret on a slow drag. Distances
    /// are inferred because the recording contains no touch markers.
    /// A larger deflection still takes a single immediate step.
    pub fn drag_pad(&mut self, dx: f32, dy: f32, now: f64, reduced: bool) {
        use Key::*;
        let distance = dx.abs().max(dy.abs());
        // The tip changes color before a stroke begins. A small motion
        // inside the hub must never schedule a repeat or change the text.
        self.tip = if distance < 5. {
            None
        } else if dx.abs() > dy.abs() {
            Some(if dx > 0. { Right } else { Left })
        } else {
            Some(if dy > 0. { Down } else { Up })
        };
        let next = if distance < 9. { None } else { self.tip };
        let preview = distance < 24. && !reduced;
        if self.direction != next {
            let delay = self.reverse_delay(now);
            self.direction = next;
            self.direction_start = next.map(|_| now);
            self.pad_repeat = next.map(|_| PadRepeat {
                first: true,
                preview,
                due: now
                    + if preview {
                        STROKE_MS + 1000. / 15. + delay
                    } else {
                        0.
                    },
            });
        } else if !preview
            && let Some(step) = &mut self.pad_repeat
            && step.preview
        {
            step.preview = false;
            step.due = now;
        }
    }

    /// Consume every elapsed deadline before accepting another pointer
    /// sample. Repeats stay on the original timeline across dropped frames.
    pub fn next_pad_step(&mut self, now: f64) -> Option<(Key, f64)> {
        let key = self.direction?;
        let step = self.pad_repeat.as_mut()?;
        if now + 0.001 < step.due {
            return None;
        }
        let at = step.due;
        step.due += if step.first { 340. } else { 95. };
        step.first = false;
        step.preview = false;
        Some((key, at))
    }
    /// At a text boundary keep the stroke visible without waking to
    /// repeat a no-op, or resetting the caret blink indefinitely.
    pub fn stop_pad_repeat(&mut self) {
        self.pad_repeat = None;
    }
    /// A short final direction leaves an independent arrow, even if a
    /// previous direction in the same gesture drew a full shaft.
    pub fn release_pad(&mut self, now: f64, commit: bool) {
        self.flick = None;
        if commit
            && let Some(key) = self.direction
            && let Some(start) = self.direction_start.or(self.pad_start)
            && (0.0..500.0).contains(&(now - start))
            // The opposite shaft can retain its final radius even after
            // fading away. Only this contact's held stroke owns the lift.
            && self.stem.iter().all(|t| !t.held || t.growth.value(now) < 0.5)
        {
            self.flick = Some(Flick {
                key,
                released: now,
                travel: self.arrow_travel(now),
            });
        }
        self.direction = None;
        self.tip = None;
        self.direction_start = None;
        self.pad_repeat = None;
    }
    /// A hold begun at the end of a new sentence has a longer initial
    /// dark interval before the first move (156.333–158.6 s). Once the
    /// caret moves, keep it visible through the return across the hub.
    pub fn cursor_caret(&self, now: f64, last_edit: f64, at_end: bool) -> (bool, f64) {
        if let Some(start) = self.pad_start {
            if last_edit >= start {
                let age = now - last_edit;
                if age < 1800. {
                    return (true, 1800. - age);
                }
                return caret_phase(age - 750.);
            }
            if at_end && start - last_edit < 400. {
                let age = now - start;
                // The bar disappears while contrast transfers to the pad.
                if age < 12. {
                    return (false, 12. - age);
                }
                if age < 1200. - 0.001 {
                    return (true, 1200. - age);
                }
                let resume = 35000. / 15.;
                if age < resume - 0.001 {
                    return (false, resume - age);
                }
                return caret_phase(age - resume);
            }
        }
        pad_caret_phase(now - last_edit)
    }
    fn arrow_travel(&self, now: f64) -> f32 {
        if let Some(start) = self.pad_start {
            // The first sample only changes the key contrast.
            let frame = ((now - start) * 0.015).clamp(0., 6.) as f32;
            // The faint projections first appear outside the white hub.
            // Radius and contrast follow separate curves (161.4–161.8 s).
            let radii = [0., 0., 0.36, 0.46, 0.54, 0.68, 1.];
            let i = (frame as usize).min(radii.len() - 2);
            return radii[i] + (radii[i + 1] - radii[i]) * (frame - i as f32);
        }
        self.cursor.value(now)
    }
    pub fn flick_arrow(&self, now: f64) -> Option<(Key, f32)> {
        let f = self.flick.as_ref()?;
        Some((f.key, f.sample(now)?))
    }
    /// The pad in multiple_recording.mp4 (165–169 s, 15 fps) dims first.
    /// The arrows appear over frames 2–5. A sustained direction draws a
    /// separate stem after about six frames, and retracts it on reversal.
    pub fn update_pad(&mut self, down: bool, now: f64, reduced: bool) {
        use Key::*;
        self.now = now;
        if reduced || down || self.flick_arrow(now).is_none() {
            self.flick = None;
        }
        if down && !reduced {
            self.pad_start.get_or_insert(now);
        } else {
            self.pad_start = None;
        }
        if !down {
            self.moved_in_contact = false;
            self.pad_repeat = None;
            self.direction = None;
            self.tip = None;
            self.direction_start = None;
        }
        let target = if down { 1. } else { 0. };
        use crate::timing::Easing::Linear;
        self.dim
            .to(target, now, if reduced { 0. } else { 12. }, Linear);
        self.cursor.to(
            target,
            now,
            if reduced {
                0.
            } else if down {
                333.
            } else {
                66.
            },
            Linear,
        );
        let delay = self.reverse_delay(now);
        for (i, key) in [Right, Down, Left, Up].iter().enumerate() {
            self.stem[i].update(self.direction == Some(*key), now, reduced, delay, down);
        }
    }
    pub fn pad_active(&self) -> bool {
        self.cursor.active(self.now)
            || self.pad_repeat.is_some()
            || self.flick_arrow(self.now).is_some()
            || self.pad_start.is_some_and(|start| self.now - start < 410.)
            || self.dim.active(self.now)
            || self
                .stem
                .iter()
                .any(|a| a.growth.active(self.now) || a.opacity.active(self.now))
    }
    pub fn face_offset(&self) -> f32 {
        self.face_offset
    }
    pub fn pan_faces(&mut self, offset: f32, width: f32) {
        let count = if self.category == 7 {
            self.recent.len()
        } else {
            32
        };
        let extent = FACE_PITCH * count.div_ceil(4) as f32 + 6.;
        self.face_offset = offset.clamp(0., (extent - width).max(0.));
    }
    pub fn mode(&mut self, key: Key, now: f64) {
        self.clear_preview();
        self.alternates = None;
        if matches!(key, Key::Category(_) | Key::Faces) {
            self.face_offset = 0.;
        }

        use Key::*;
        match key {
            Shift if self.layout == Layout::Symbols => self.second_symbols = !self.second_symbols,
            Shift => {
                let double = self.last_shift.is_some_and(|t| now - t < 350.);
                self.locked = double && !self.locked;
                self.upper = self.locked || !self.upper;
                self.last_shift = if double { None } else { Some(now) }
            }
            NumberPad if self.scope == InputScope::SmsAddress => {
                self.second_symbols = false;
                self.last_shift = None;
                self.layout = if self.layout == Layout::PhoneNumber {
                    Layout::Letters
                } else {
                    Layout::PhoneNumber
                };
            }
            Symbols => {
                // The page selector is independent of one-shot Shift and Caps Lock.
                self.second_symbols = false;
                self.last_shift = None;
                self.layout = if self.layout == Layout::Symbols {
                    Layout::Letters
                } else {
                    Layout::Symbols
                }
            }
            Faces => {
                self.layout = if self.layout == Layout::Faces {
                    Layout::Letters
                } else {
                    Layout::Faces
                }
            }
            Category(i) => self.category = i.min(7),
            Char(c) if self.layout == Layout::Faces => {
                self.recent.retain(|v| *v != c);
                self.recent.insert(0, c);
                self.recent.truncate(32);
            }
            Char(_) | Word(_) => {
                self.last_shift = None;
                self.upper = self.locked
            }
            _ => (),
        }
    }
}
/// Approximate advances at the 17-unit prediction size. Fit both rows
/// visible as the caret crosses Y at 165–168 s. Use the same widths for
/// paint and input regardless of the renderer's fallback font.
fn prediction_width(word: &str) -> f32 {
    25. + word
        .chars()
        .map(|c| match c {
            'I' | 'i' | 'l' | '.' | ',' | '!' | ' ' => 4.,
            'r' | 't' | 'f' | 'j' => 6.,
            's' => 7.5,
            'y' | 'v' | 'x' | 'z' | 'c' => 8.,
            'Y' | 'e' => 9.5,
            'B' | 'K' | 'h' | 'o' => 10.,
            'U' => 12.5,
            'N' | 'O' | 'G' | 'D' | 'w' => 13.,
            'M' | 'W' | 'm' => 15.5,
            _ if c.is_ascii_uppercase() => 11.,
            _ if c as u32 >= 0x2e80 => 17.,
            _ => 9.,
        })
        .sum::<f32>()
}

impl<A> Phone<A> {
    // Keep hardware-style legends independent of the platform symbol font.
    // The last column is clipped by the leading gutter. The legend remains
    // centered on the untrimmed key, just as on the Lumia.
    fn key_icon(&mut self, b: Rect, key: Key, locked: bool, ink: Color, bg: Color) {
        let x = b.x
            + b.width * 0.5
            + if matches!(key, Key::Delete | Key::Enter) {
                2.
            } else {
                0.
            };
        let y = b.y + b.height * 0.5;
        let mut path = |points: &[[f32; 2]]| {
            for pair in points.windows(2) {
                self.line(
                    [x + pair[0][0], y + pair[0][1]],
                    [x + pair[1][0], y + pair[1][1]],
                    1.,
                    ink,
                );
            }
        };
        match key {
            Key::Delete => {
                path(&[
                    [-8., 0.],
                    [-2., -6.],
                    [8., -6.],
                    [8., 6.],
                    [-2., 6.],
                    [-8., 0.],
                ]);
                path(&[[-1., -2.5], [4., 2.5]]);
                path(&[[-1., 2.5], [4., -2.5]]);
            }
            Key::Enter => {
                path(&[[6., -5.], [6., 0.], [-6., 0.]]);
                path(&[[-1., -5.], [-6., 0.], [-1., 5.]]);
            }
            Key::Shift => {
                path(&[[-5., -1.], [0., -6.], [5., -1.]]);
                path(&[[0., -6.], [0., 6.]]);
                if locked {
                    path(&[[-5., 8.], [5., 8.]])
                }
            }
            Key::Faces => {
                for (dx, dy, r, c) in [
                    (0., 0., 8.6, ink),
                    (0., 0., 7.6, bg),
                    (-3., -2., 1., ink),
                    (3., -2., 1., ink),
                ] {
                    self.commands.push(D::Ellipse {
                        bounds: rect(x + dx - r, y + dy - r, r * 2., r * 2.),
                        color: c,
                    });
                }
                // Place the smile above the face fill.
                for side in [-1., 1.] {
                    self.line([x, y + 5.], [x + side * 3., y + 4.], 1., ink);
                    self.line([x + side * 3., y + 4.], [x + side * 4.5, y + 2.], 1., ink);
                }
            }
            _ => unreachable!(),
        }
    }

    fn key_legend(&mut self, image: Image, cx: f32, cy: f32) {
        let w = image.width() as f32 * 0.8;
        let h = image.height() as f32 * 0.8;
        self.image(rect(cx - w * 0.5, cy - h * 0.5, w, h), image);
    }

    pub fn keyboard(
        &mut self,
        r: Rect,
        k: &Keyboard,
        pressed: Option<Key>,
        words: &[String],
        action: impl Fn(Key) -> A,
    ) {
        use Key::*;
        // The captured phone has a narrow leading gutter. Extend the first
        // hit target through it so the edge remains usable.
        let gutter = r.width / 90.;
        let left_edge = r.x + gutter;
        // Ten full pitches span the display. Only the trailing key is
        // shortened by the gutter, so interior previews stay centered.
        let pitch = r.width / 10.;
        let top = r.y + 45.;
        let symbols = k.layout == Layout::Symbols;
        let numeric = k.layout == Layout::PhoneNumber;
        let ink = if k.light { BLACK } else { WHITE };
        let surface = if k.light {
            Color(215, 219, 216, 255)
        } else {
            Color(25, 25, 25, 255)
        };
        if k.light && k.lifted {
            // At 152.8 s the blue tab shows through the gap above Enter.
            // Predictions keep their opaque strip as the keys pass over it.
            self.fill(rect(r.x, r.y, r.width, 45.), surface);
            self.fill(
                rect(r.x, top, r.width, r.height - 45.),
                Color(222, 220, 222, 166),
            );
        } else {
            self.fill(r, surface);
        }
        let mut left = left_edge;
        for (i, s) in words.iter().enumerate() {
            if k.layout != Layout::Letters {
                break;
            }
            let width = prediction_width(s).min(r.width);
            if left >= r.x + r.width {
                break;
            }
            let b = rect(left, r.y, width, 44.);
            left += width;
            let selected = pressed == Some(Word(i));
            if !selected
                && let Some(image) = k.prediction.and_then(|get| get(s, !k.light))
                && image.width() as f32 * 0.8 <= b.width
            {
                let cx = r.x + ((b.x - r.x + b.width * 0.5) * 1.25).round() * 0.8;
                // A resting pane starts at 413.75 px and the ink centers at 444.
                self.key_legend(image, cx, b.y + 24.2);
            } else {
                self.text(
                    rect(b.x, b.y + 4.8, b.width, b.height),
                    s,
                    17.,
                    if selected { self.accent } else { ink },
                    1,
                );
            }
            let visible = rect(b.x, b.y, b.width.min(r.x + r.width - b.x), b.height);
            self.target(visible, &format!("Suggestion {s}"), action(Word(i)))
        }
        if k.layout == Layout::Faces {
            self.commands.push(D::PushClip(r));
        }
        let mut space_grip = None;
        let mut bubble = None;
        let mut draw = |x: f32, y: usize, w: f32, label: &str, key: Key| {
            let face = k.layout == Layout::Faces && matches!(key, Char(_) | Emoticon(_));
            let b = if face {
                rect(
                    r.x + 5.6 + x * FACE_PITCH - k.face_offset,
                    top + y as f32 * 41.,
                    FACE_PITCH,
                    if y == 3 { 38. } else { 41. },
                )
            } else {
                let height = 54.;
                rect(
                    left_edge + x * pitch,
                    top + y as f32 * height,
                    (w * pitch).min(r.width - gutter - x * pitch),
                    height,
                )
            };
            let echo = k.release_frame(k.now).filter(|(c, frame)| {
                pressed.is_none() && *frame == 0 && key == Char(c.to_ascii_lowercase())
            });
            let hit = pressed == Some(key)
                || echo.is_some()
                || pressed.is_none() && key == Char(' ') && k.space_echo(k.now);
            let regular = matches!(key, Char(_) | Category(_) | Emoticon(_));
            // The category strip has one selection. Its highlight changes
            // with the grid on release, including a slide to another category.
            let active = hit && !matches!(key, Category(_))
                || key == Shift && !symbols && k.upper && (k.locked || k.last_shift.is_some())
                || key == Category(k.category);
            let bg = if active {
                self.accent
            } else if k.light {
                if regular {
                    Color(247, 251, 247, 255)
                } else {
                    Color(175, 175, 175, 255)
                }
            } else if regular {
                Color(68, 68, 68, 255)
            } else {
                Color(45, 45, 45, 255)
            };
            let key_bounds = if face {
                // Row separators in the projection begin at 519, 571 and 622 px.
                let y0 = [0., 40.8, 82.4, 123.2][y];
                let y1 = [39.2, 80.8, 121.6, 160.][y];
                let left = (8. + x * 58.75).round() * 0.8;
                rect(r.x + left - k.face_offset, top + y0, 45.6, y1 - y0)
            } else if k.light && matches!(k.layout, Layout::Letters | Layout::Symbols) {
                // In the projection the rows start at 471, 539, 607
                // and 675. Preserve the larger, contiguous touch cells.
                let inset = if y == 0 { 2.4 } else { 2. };
                let right = if b.x + b.width >= r.x + r.width {
                    0.
                } else {
                    inset
                };
                rect(
                    b.x + inset,
                    top + 0.8
                        + y as f32 * 54.4
                        + if y == 3 && k.dismissing_search {
                            0.8
                        } else {
                            0.
                        },
                    b.width - inset - right,
                    50.4,
                )
            } else {
                rect(b.x + 1.6, b.y + 1.6, b.width - 3.2, b.height - 3.2)
            };
            self.fill(key_bounds, bg);
            if k.layout == Layout::Faces
                && let Some(image) = k.glyph.and_then(|get| get(key, active || !k.light))
            {
                let bounds = if face {
                    // Pixel-aligned in the captured 450 px projection.
                    let cx = (37. + x * 58.75).round() * 0.8;
                    rect(
                        r.x + cx - 16.8 - k.face_offset,
                        top + 3.2 + y as f32 * 40.8,
                        33.6,
                        33.6,
                    )
                } else {
                    // Category masks are sampled on integer pixel centers.
                    rect(b.x + 3.2, b.y + 12.4, 28.8, 28.8)
                };
                self.image(bounds, image);
            } else if matches!(k.layout, Layout::Letters | Layout::Symbols)
                && let Char(c) = key
                && c != ' '
                && let Some(image) = k
                    .legend
                    .and_then(|get| get(Legend::Key(c), active || !k.light))
            {
                // Keep the centers on the recorded 45 × 68 pixel grid.
                // A shortened trailing key still has a full optical pitch.
                // Snap relative to the pane, preserving fractional motion.
                let cx = r.x + ((left_edge - r.x + (x + 0.5) * pitch) * 1.25).round() * 0.8;
                let cy = top + (32. + y as f32 * 68.) * 0.8;
                self.key_legend(image, cx, cy);
            } else if key == Char(' ') {
                // Keep the handle attached to the painted key through drag,
                // release echo and the final one-pixel search dismissal shift.
                let grip = if k.light {
                    let ink = if active {
                        WHITE.opacity(0.49)
                    } else {
                        BLACK.opacity(0.25)
                    };
                    (key_bounds.y + 4.8, 2.4, 1.6, ink)
                } else {
                    (top + 169., 3., 1., MUTED)
                };
                space_grip = Some(grip);
                let (alpha, dx) = k.language.presentation(k.now);
                self.commands.push(D::PushClip(b));
                if let Some(image) = k.legend.and_then(|get| {
                    get(
                        Legend::Language {
                            british: k.language.british(),
                        },
                        active || !k.light,
                    )
                }) {
                    let center_x = r.x + ((b.x - r.x + b.width * 0.5) * 1.25).round() * 0.8;
                    self.begin_pose(b, motion::Pose::fade(alpha));
                    self.key_legend(image, center_x + dx, top + 238. * 0.8);
                    self.end_pose();
                } else {
                    let color = if active || !k.light { WHITE } else { BLACK }.opacity(
                        alpha
                            * if active {
                                0.84
                            } else if k.light {
                                0.52
                            } else {
                                0.78
                            },
                    );
                    let cx = b.x + b.width * 0.5 + dx;
                    let cy = b.y + b.height * 0.5 + 0.8;
                    self.text(
                        rect(b.x + dx, b.y + 3.2, b.width, b.height),
                        k.language.caption(),
                        11.5,
                        color,
                        1,
                    );
                    for side in [-1., 1.] {
                        for dy in [-4., 4.] {
                            self.line(
                                [cx + side * 33., cy],
                                [cx + side * 29., cy + dy],
                                0.65,
                                color,
                            )
                        }
                    }
                }
                self.commands.push(D::PopClip);
            } else if symbols && key == Shift {
                let x = b.x + b.width * 0.5;
                let y = b.y + b.height * 0.5;
                let color = if active { WHITE } else { ink };
                self.commands.push(D::Outline {
                    bounds: rect(x - 7., y - 7., 14., 14.),
                    radius: 7.,
                    width: 1.,
                    color,
                });
                let side = if k.second_symbols { -1. } else { 1. };
                for dy in [-3.6, 3.6] {
                    self.line([x - side * 1.6, y + dy], [x + side * 1.6, y], 1., color);
                }
            } else if key == NumberPad && !numeric {
                for row in 0..4 {
                    for col in 0..3 {
                        self.fill(
                            rect(
                                b.x + b.width * 0.5 - 6. + col as f32 * 5.,
                                b.y + b.height * 0.5 - 8.5 + row as f32 * 5.,
                                2.4,
                                2.4,
                            ),
                            if active { WHITE } else { ink },
                        );
                    }
                }
            } else if key == Delete
                || k.layout != Layout::Faces && matches!(key, Shift | Enter | Faces)
            {
                // Optical centers relative to the touch cells in the light
                // B → G → Y and floating keyboard sequence (148.2–153.27 s).
                // Keep fractional offsets as the keyboard moves.
                let mut icon = b;
                if k.light && k.layout == Layout::Letters {
                    let (dx, dy) = match key {
                        Shift => (0.4, 0.),
                        Delete => (0.2, -0.4),
                        Faces => (-0.1, 0.55),
                        Enter => (-0.1, 0.9),
                        _ => (0., 0.),
                    };
                    icon.x += dx;
                    icon.y += dy;
                }
                self.key_icon(icon, key, k.locked, if active { WHITE } else { ink }, bg);
            } else {
                let mut text = b;
                // Align optical centers to rows 502, 570 and 638 at 450 × 800.
                if k.layout != Layout::Faces || key == Faces {
                    text.y += if y == 2 { 3.2 } else { 2.4 };
                }
                if face && matches!(key, Emoticon(_)) {
                    text.y += 4.;
                }
                self.text(
                    text,
                    label,
                    if numeric && matches!(key, Char(_)) {
                        23.
                    } else if face && matches!(key, Char(_)) {
                        26.
                    } else if face {
                        18.
                    } else if label.chars().count() > 1 {
                        12.
                    } else if matches!(key, Char(_)) {
                        17.
                    } else {
                        19.
                    },
                    if active { WHITE } else { ink },
                    1,
                );
            }
            self.target(
                if face {
                    let x = b.x.max(r.x);
                    rect(
                        x,
                        b.y,
                        ((b.x + b.width).min(r.x + r.width) - x).max(0.),
                        b.height,
                    )
                } else if x == 0. {
                    rect(r.x, b.y, b.width + gutter, b.height)
                } else {
                    b
                },
                match key {
                    Shift if symbols && k.second_symbols => "Previous symbols",
                    Shift if symbols => "More symbols",
                    Shift => "Shift",
                    NumberPad if numeric => "abc",
                    NumberPad => "Phone number keypad",
                    Enter if k.scope == InputScope::SmsAddress => "Next field",
                    Enter => "Enter",
                    Delete => "Backspace",
                    Char(' ') => "Space",
                    _ => label,
                },
                action(key),
            );
            if key == Symbols && k.layout == Layout::Letters {
                for dx in [6., 10.4, 14.8] {
                    self.commands.push(D::Ellipse {
                        bounds: rect(b.x + dx, b.y + 8., 1.2, 1.2),
                        color: if active { WHITE } else { ink.opacity(0.45) },
                    });
                }
            }
            if hit && regular && key != Char(' ') && k.layout != Layout::Faces {
                bubble = Some((
                    b,
                    echo.map_or_else(|| label.to_owned(), |(c, _)| c.to_string()),
                ))
            }
        };
        if numeric {
            // Same row baselines and touch feedback as the alphabet. The
            // command column leaves a standard three-by-four telephone pad.
            for (i, c) in "123456789*0#".chars().enumerate() {
                draw((i % 3) as f32 * 2.5, i / 3, 2.5, &c.to_string(), Char(c));
            }
            draw(7.5, 0, 2.5, "⌫", Delete);
            draw(7.5, 1, 2.5, "+", Char('+'));
            draw(7.5, 2, 2.5, "abc", NumberPad);
            draw(7.5, 3, 2.5, "↵", Enter);
        } else if k.layout == Layout::Faces {
            // Lumia fills the emoji page down each column.
            for i in 0..32 {
                let x = (i / 4) as f32;
                if k.category == 6 {
                    let text = TEXT_FACES[i];
                    draw(x, i % 4, 1.25, text, Emoticon(text));
                } else {
                    let c = if k.category == 7 {
                        k.recent.get(i).copied()
                    } else {
                        FACES[k.category].chars().nth(i)
                    };
                    if let Some(c) = c {
                        draw(x, i % 4, 1.25, &c.to_string(), Char(c));
                    }
                }
            }
        } else {
            let rows = if k.layout == Layout::Letters {
                ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
            } else if k.second_symbols {
                [
                    "[]{}<>^~|`",
                    if k.language.british() {
                        "€$¥¢§©®°•÷"
                    } else {
                        "€£¥¢§©®°•÷"
                    },
                    "_+=%&*/",
                ]
            } else {
                // multiple_recording 144.4 s. The second row spans all ten keys.
                [
                    "1234567890",
                    if k.language.british() {
                        "@#£%&*()-\\"
                    } else {
                        "@#$%&*()-\\"
                    },
                    "!;:'\"?/",
                ]
            };
            for (i, row) in rows.iter().enumerate() {
                for (j, mut c) in row.chars().enumerate() {
                    if !symbols && k.upper {
                        c = c.to_ascii_uppercase()
                    }
                    draw(
                        [0., if symbols { 0. } else { 0.5 }, 1.5][i] + j as f32,
                        i,
                        1.,
                        &c.to_string(),
                        Char(c),
                    )
                }
            }
            draw(0., 2, 1.5, if k.locked { "⇪" } else { "↑" }, Shift);
            draw(8.5, 2, 1.5, "⌫", Delete);
        }
        if k.layout == Layout::Faces {
            draw(0., 3, 1., "abc", Faces);
            for (i, c) in ["◷", "☺", "👩", "🎈", "🍕", "🚗", "♡", ";-)"]
                .iter()
                .enumerate()
            {
                draw(1. + i as f32, 3, 1., c, Category((i + 7) % 8))
            }
            draw(9., 3, 1., "⌫", Delete);
            self.commands.push(D::PopClip);
        } else if !numeric {
            draw(
                0.,
                3,
                1.5,
                if k.layout == Layout::Symbols {
                    "abc"
                } else {
                    "&123"
                },
                Symbols,
            );
            // The smiley key disappears on release. The cursor pad moves with
            // the comma, and Space grows into the newly available pitch.
            let comma = if symbols { 1.5 } else { 2.5 };
            let space_center = left_edge + pitch * (comma + 8.5) * 0.5;
            if !symbols && k.scope == InputScope::SmsAddress {
                draw(1.5, 3, 1., "123", NumberPad);
            } else if !symbols {
                draw(1.5, 3, 1.0, "☺", Faces);
            }
            draw(comma, 3, 1., ",", Char(','));
            draw(comma + 1., 3, 6.5 - comma, k.language.caption(), Char(' '));
            draw(7.5, 3, 1., ".", Char('.'));
            draw(8.5, 3, 1.5, "↵", Enter);
            let dim = k.dim.value(k.now);
            let t = k.cursor.value(k.now);
            if t > 0. {
                self.fill(
                    rect(r.x, top, r.width, r.height - 45.),
                    if k.light {
                        Color(247, 251, 247, 255)
                    } else {
                        surface
                    }
                    .opacity(dim * 0.57),
                );
            }
            if let Some((y, gap, height, ink)) = space_grip {
                for edge in [y, y + gap] {
                    self.fill(rect(space_center - 7., edge, 14., height), ink);
                }
            }
            // The Lumia cursor pad fans out over the surrounding keys.
            let center = [left_edge + pitch * comma, top + 162.];
            for (size, c) in [
                (
                    22.,
                    if k.light {
                        surface
                    } else {
                        Color(85, 85, 85, 255)
                    },
                ),
                (14., WHITE),
                (6., self.accent),
            ] {
                self.commands.push(D::Ellipse {
                    bounds: rect(
                        left_edge + pitch * comma - size / 2.,
                        top + 162. - size / 2.,
                        size,
                        size,
                    ),
                    color: c,
                })
            }
            for (i, [dx, dy]) in [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]]
                .into_iter()
                .enumerate()
            {
                let (length, alpha) = k.stem[i].sample(k.now);
                let lingering =
                    !k.stem[i].partial && length >= 39.9 && alpha > 0. && !k.stem[i].held;
                let flick = k
                    .flick_arrow(k.now)
                    .filter(|(key, _)| *key == [Right, Down, Left, Up][i]);
                if (t <= 0. || (k.flick.is_some() && dim <= 0.)) && !lingering && flick.is_none() {
                    continue;
                }
                let [x, y] = center;
                let travel = if let Some((_, progress)) = flick {
                    progress
                } else if lingering {
                    1.
                } else {
                    k.arrow_travel(k.now)
                };
                let radius = 5. + 35.6 * travel;
                let tip = [x + dx * radius, y + dy * radius];
                if length > 0. && alpha > 0. {
                    self.line(
                        center,
                        [x + dx * length, y + dy * length],
                        2.4,
                        self.accent.opacity(alpha * (length / 40.).powf(1.2) * 0.94),
                    );
                }
                let active = flick.is_some()
                    || k.tip == Some([Right, Down, Left, Up][i])
                    || k.stem[i].held
                    || (lingering && (t < 1. || alpha > 0.98));
                let opacity = if lingering {
                    // The tip keeps its contrast while the shaft fades.
                    (alpha * 20.).min(1.)
                } else if flick.is_some() {
                    k.flick.as_ref().map_or(0., |f| f.contrast(travel))
                } else if active {
                    tip_contrast(travel)
                } else {
                    travel.powf(2.35)
                };
                for side in [-1., 1.] {
                    let end = [
                        tip[0] - dx * 8. + dy * side * 8.,
                        tip[1] - dy * 8. - dx * side * 8.,
                    ];
                    self.line(
                        tip,
                        end,
                        if active { 1.4 } else { 1.3 },
                        if active {
                            self.accent.opacity(
                                opacity
                                    * if k.light && dx > 0. {
                                        0.765
                                    } else if k.light || lingering || length >= 39.9 {
                                        0.976
                                    } else {
                                        1.
                                    },
                            )
                        } else {
                            ink.opacity(opacity)
                        },
                    );
                }
            }
            self.target(
                rect(center[0] - 12., center[1] - 12., 24., 24.),
                "Move cursor",
                action(Cursor),
            );
        }
        if let Some(row) = k
            .alternates
            .filter(|a| a.remaining(k.now).is_none() && pressed == Some(Char(a.letter)))
        {
            self.stroke(row.row, surface, 3.);
            self.fill(row.row, surface);
            let width = row.row.width / row.count() as f32;
            for i in 0..row.count() {
                let cell = rect(
                    row.row.x + i as f32 * width,
                    row.row.y,
                    width,
                    row.row.height,
                );
                let selected = row.selected == Some(i);
                if selected {
                    self.fill(cell, self.accent);
                }
                self.text(
                    rect(cell.x, cell.y + 5.6, width, cell.height),
                    &row.character(i).to_string(),
                    29.,
                    if selected { WHITE } else { ink },
                    1,
                );
            }
        } else if let Some((b, label)) = bubble {
            let mut p = preview_bounds(r, b);
            if k.light && k.layout == Layout::Letters {
                // Three preview tops measured during B → G → Y. Snap
                // relative to the pane so the keyboard can still move.
                let row = ((b.y - top) / 54.).round() as usize;
                p.y = top + [-60.8, -6.4, 48.8, 102.4][row.min(3)];
                p.x = r.x + ((p.x - r.x) * 1.25).round() * 0.8;
                p.x = p.x.min(r.x + r.width - p.width);
            }
            self.stroke(p, surface, 3.);
            self.fill(p, self.accent);
            if let Some(image) = label
                .chars()
                .next()
                .filter(|_| label.chars().count() == 1)
                .and_then(|c| k.legend.and_then(|get| get(Legend::Preview(c), true)))
            {
                // The magnifier has a 73 px face. Center its ink on
                // the trailing pixel so the raster moves with the face.
                self.key_legend(image, p.x + p.width * 0.5, p.y + 37. * 0.8);
            } else {
                // The thin preview face has a different baseline than the key.
                self.text(
                    rect(p.x, p.y + 5.6, p.width, p.height),
                    &label,
                    29.,
                    WHITE,
                    1,
                )
            }
        }
    }
}

/// Usable editor region when the full-width input pane is raised.
/// Both the docked and floating positions follow the reveal fraction.
/// Keep the editor above the pane on ties.
pub fn editor_region(bounds: Rect, visible_height: f32, lift: f32) -> Rect {
    let h = visible_height.clamp(0., HEIGHT);
    let below = (lift.max(0.) * h / HEIGHT + h - HEIGHT).clamp(0., bounds.height);
    let above = (bounds.height - h - lift.max(0.) * h / HEIGHT).max(0.);
    if below > above {
        rect(
            bounds.x,
            bounds.y + bounds.height - below,
            bounds.width,
            below,
        )
    } else {
        rect(bounds.x, bounds.y, bounds.width, above)
    }
}

/// Keep a word around the insertion point, including its untyped suffix.
/// Byte boundaries here are also valid Rust string boundaries.
pub fn word_range(text: &str, caret: usize) -> std::ops::Range<usize> {
    let pos = text.floor_char_boundary(caret.min(text.len()));
    let word = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '’');
    let start = text[..pos]
        .char_indices()
        .rev()
        .take_while(|(_, c)| word(*c))
        .last()
        .map_or(pos, |(i, _)| i);
    let end = pos
        + text[pos..]
            .find(|c: char| !word(c))
            .unwrap_or(text.len() - pos);
    start..end
}

/// After a cursor move, labels switch case immediately. Predictions
/// follow two or three frames later in the 15 Hz recording at 163 s.
pub fn prediction_delay(replacing: bool) -> f64 {
    if replacing { 175. } else { 130. }
}
/// During the 165 s reversal, the caret goes dark on frames 6 and
/// 33, lighting again on 12 and 40. Keep the first edge tied to the
/// last edit and repeat the observed 27-frame interval for longer holds.
pub fn pad_caret_phase(age: f64) -> (bool, f64) {
    if age < 1450. {
        return caret_phase(age);
    }
    if age < 2850. {
        return (true, 2850. - age);
    }
    let phase = (age - 2850.).rem_euclid(1800.);
    if phase < 465. {
        (false, 465. - phase)
    } else {
        (true, 1800. - phase)
    }
}
/// Hold steady during cursor-pad stepping. The first blink after the
/// final move at 164.33 s starts at 165.4 s and lasts about 400 ms.
pub fn caret_visible(age: f64) -> bool {
    caret_phase(age).0
}
/// Visibility and delay to the next edge, in milliseconds. Use the same
/// clock as input so paused replays and live keyboards blink identically.
pub fn caret_phase(age: f64) -> (bool, f64) {
    if age < 1050. {
        return (true, 1050. - age);
    }
    let phase = (age - 1050.).rem_euclid(1000.);
    if phase < 400. {
        (false, 400. - phase)
    } else {
        (true, 1000. - phase)
    }
}
/// During the Space hold at 150.267 s, the outline appears at frame 37.
/// The insertion bar stays visible until frame 51, is hidden through
/// frame 63, then lights again at 64. The next dark interval starts at
/// 73. Repeat that cadence for drags longer than the recorded gesture.
pub fn reposition_caret(age: f64) -> (bool, f64) {
    let frame = age * 0.015 + 0.00001;
    if frame < 14. {
        return (true, (14. - frame) / 0.015);
    }
    let phase = (frame - 14.).rem_euclid(22.);
    if phase < 13. {
        (false, (13. - phase) / 0.015)
    } else {
        (true, (22. - phase) / 0.015)
    }
}
pub fn sentence_start(before: &str) -> bool {
    let trimmed = before.trim_end_matches([' ', '\t']);
    trimmed.is_empty()
        || trimmed.ends_with('\n')
        || (trimmed.len() != before.len() && trimmed.ends_with(['.', '!', '?']))
}

/// Independent caret geometry keeps the following characters stationary.
/// The canvas renderer scales long labels to fit their available width.
pub fn insertion_bar(field: Rect, prefix: f32, total: f32) -> Rect {
    let scale = field.width / total.max(field.width).max(1.);
    let x = field.x + (prefix * scale).clamp(0., field.width.max(0.));
    rect(x - 0.6, field.y + (field.height - 20.) * 0.5, 1.2, 20.)
}

/// Empty phone search, multiple_recording 131.133 s. The insertion point
/// remains lit through keyboard admission and the first ring pulse. Use the
/// observed blink boundaries through the first three cycles, then repeat
/// the last complete cycle until input takes over.
pub fn search_focus_caret(age: f64) -> (bool, f64) {
    let frame = age.max(0.) * 0.015 + 1e-8;
    let frame = if frame >= 107. {
        107. + (frame - 107.).rem_euclid(29.)
    } else {
        frame
    };
    let edges = [48., 62., 77., 92., 107., 121., 136.];
    let i = edges.partition_point(|&edge| edge <= frame);
    (i.is_multiple_of(2), (edges[i] - frame + 1e-8) / 0.015)
}
