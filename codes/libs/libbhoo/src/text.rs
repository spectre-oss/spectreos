use crate::DrawCommand;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontFamily {
    #[default]
    System,
    Sans,
    Serif,
    Monospace,
}

/// User preference for text that uses the system font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemFont {
    #[default]
    Default,
    Serif,
    Monospace,
    CompactSans,
}

impl SystemFont {
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Serif,
            2 => Self::Monospace,
            3 => Self::CompactSans,
            _ => Self::Default,
        }
    }

    /// Read the Spectre session preference used by native libbhoo hosts.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_session() -> Self {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
            });
        config
            .and_then(|path| std::fs::read_to_string(path.join("wisp/settings.conf")).ok())
            .and_then(|settings| {
                settings.lines().rev().find_map(|line| {
                    let (key, value) = line.split_once('=')?;
                    if key.trim() != "font_style" {
                        return None;
                    }
                    value.trim().parse::<usize>().ok()
                })
            })
            .map_or(Self::Default, |index| Self::from_index(index.min(3)))
    }

    /// Apply the preference to text commands built outside a libbhoo frame.
    pub fn resolve_commands(self, commands: &mut [DrawCommand]) {
        for command in commands {
            if let DrawCommand::Text { style, .. } = command
                && style.family == FontFamily::System
            {
                *style = self.apply(*style);
            }
        }
    }

    /// Apply this choice explicitly, for example when painting a font sample.
    pub fn apply(self, mut style: TextStyle) -> TextStyle {
        style.family = match self {
            Self::Default | Self::CompactSans => FontFamily::Sans,
            Self::Serif => FontFamily::Serif,
            Self::Monospace => FontFamily::Monospace,
        };
        if self == Self::CompactSans {
            style.letter_spacing -= 0.38;
        }
        style
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    /// 0 = start, 1 = center, 2 = end.
    pub align: u8,
    pub padding: f32,
    pub letter_spacing: f32,
    pub italic: bool,
    pub family: FontFamily,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 16.0,
            weight: 400,
            align: 0,
            padding: 0.0,
            letter_spacing: 0.0,
            italic: false,
            family: FontFamily::System,
        }
    }
}
impl TextStyle {
    pub const LABEL: Self = Self {
        size: 14.0,
        weight: 500,
        align: 1,
        padding: 16.0,
        letter_spacing: 0.096,
        italic: false,
        family: FontFamily::System,
    };
}

/// Backend-supplied normalized ASCII advances. Fixed storage; no per-frame font queries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMetrics {
    pub normal: [f32; 95],
    pub medium: [f32; 95],
    pub serif: [[f32; 95]; 2],
    pub monospace: [[f32; 95]; 2],
    /// Normalized password-mask bullet advance, by font family and weight.
    pub bullet: [[f32; 2]; 3],
    pub system_font: SystemFont,
    /// Baseline displacement from the center of a text line, in em units.
    pub normal_baseline_offset: f32,
    pub medium_baseline_offset: f32,
}
impl Default for TextMetrics {
    fn default() -> Self {
        Self {
            normal: [0.55; 95],
            medium: [0.55; 95],
            serif: [[0.55; 95]; 2],
            monospace: [[0.60; 95]; 2],
            bullet: [[0.35; 2], [0.35; 2], [0.60; 2]],
            system_font: SystemFont::Default,
            normal_baseline_offset: 0.3,
            medium_baseline_offset: 0.3,
        }
    }
}
impl TextMetrics {
    /// Set browser-calibrated ASCII advances for a family and two weight groups.
    pub fn set_family_advance(&mut self, family: u32, code: u32, normal: f32, medium: f32) {
        if code == '•' as u32
            && family < 3
            && (0.0..=2.0).contains(&normal)
            && (0.0..=2.0).contains(&medium)
        {
            self.bullet[family as usize] = [normal, medium];
            return;
        }
        if !(32..127).contains(&code)
            || !(0.0..=2.0).contains(&normal)
            || !(0.0..=2.0).contains(&medium)
        {
            return;
        }
        let index = code as usize - 32;
        match family {
            0 => {
                self.normal[index] = normal;
                self.medium[index] = medium;
            }
            1 => {
                self.serif[0][index] = normal;
                self.serif[1][index] = medium;
            }
            2 => {
                self.monospace[0][index] = normal;
                self.monospace[1][index] = medium;
            }
            _ => {}
        }
    }

    #[inline]
    fn resolve(&self, style: TextStyle) -> TextStyle {
        if style.family == FontFamily::System {
            self.system_font.apply(style)
        } else {
            style
        }
    }

    pub(crate) fn ascii_advances(&self, style: TextStyle) -> (&[f32; 95], f32) {
        let style = self.resolve(style);
        let medium = style.weight >= 500;
        let advances = match style.family {
            FontFamily::Serif => &self.serif[usize::from(medium)],
            FontFamily::Monospace => &self.monospace[usize::from(medium)],
            _ if medium => &self.medium,
            _ => &self.normal,
        };
        (advances, style.size)
    }

    pub fn lines(
        &self,
        text: &str,
        max_width: f32,
        style: TextStyle,
        mut line: impl FnMut(&str),
    ) -> usize {
        let style = self.resolve(style);
        let medium = style.weight >= 500;
        let advances = match style.family {
            FontFamily::Serif => &self.serif[usize::from(medium)],
            FontFamily::Monospace => &self.monospace[usize::from(medium)],
            _ if medium => &self.medium,
            _ => &self.normal,
        };
        if text.is_ascii() {
            let bytes = text.as_bytes();
            let len = bytes.len();
            let size = style.size;
            let ls = style.letter_spacing;
            let space_w = advances[0] * size;
            let mut i = 0;
            let mut start = 0;
            let mut end = 0;
            let mut width = 0.0_f32;
            let mut count = 0;
            while i < len {
                let gap_start = i;
                let mut has_newline = false;
                while i < len && bytes[i].is_ascii_whitespace() {
                    if bytes[i] == b'\n' {
                        has_newline = true;
                    }
                    i += 1;
                }
                if i >= len {
                    break;
                }
                let word_start = i;
                let mut word_sum = 0.0_f32;
                let mut word_chars = 0_i32;
                while i < len && !bytes[i].is_ascii_whitespace() {
                    let idx = bytes[i].wrapping_sub(32);
                    if idx < 95 {
                        word_sum += advances[idx as usize];
                        word_chars += 1;
                    }
                    i += 1;
                }
                let w = word_sum * size + (word_chars - 1).max(0) as f32 * ls;
                let gap = if end > start {
                    if word_start - gap_start == 1 && bytes[gap_start] == b' ' {
                        space_w
                    } else {
                        let mut gap_sum = 0.0_f32;
                        let mut gap_chars = 0_i32;
                        for &b in &bytes[gap_start..word_start] {
                            let idx = b.wrapping_sub(32);
                            if idx < 95 {
                                gap_sum += advances[idx as usize];
                                gap_chars += 1;
                            }
                        }
                        gap_sum * size + (gap_chars - 1).max(0) as f32 * ls
                    }
                } else {
                    0.0
                };
                if end > start && (width + gap + w > max_width || has_newline) {
                    line(&text[start..end]);
                    count += 1;
                    start = word_start;
                    width = w;
                } else {
                    if end == start {
                        start = word_start;
                    }
                    width += gap + w;
                }
                end = i;
            }
            if end > start {
                line(&text[start..end]);
                count += 1;
            } else if count == 0 {
                line("");
                count = 1;
            }
            return count;
        }
        let mut start = 0;
        let mut end = 0;
        let mut width = 0.0;
        let mut count = 0;
        for word in text.split_whitespace() {
            let offset = word.as_ptr() as usize - text.as_ptr() as usize;
            let w = self.width_resolved(word, style, medium, advances);
            let gap = if end > start {
                self.width_resolved(&text[end..offset], style, medium, advances)
            } else {
                0.0
            };
            if end > start && (width + gap + w > max_width || text[end..offset].contains('\n')) {
                line(&text[start..end]);
                count += 1;
                start = offset;
                width = w;
            } else {
                if end == start {
                    start = offset;
                }
                width += gap + w;
            }
            end = offset + word.len();
        }
        if end > start {
            line(&text[start..end]);
            count += 1;
        } else if count == 0 {
            line("");
            count = 1;
        }
        count
    }

    pub fn width(&self, text: &str, style: TextStyle) -> f32 {
        let style = self.resolve(style);
        let medium = style.weight >= 500;
        let advances = match style.family {
            FontFamily::Serif => &self.serif[usize::from(medium)],
            FontFamily::Monospace => &self.monospace[usize::from(medium)],
            _ if medium => &self.medium,
            _ => &self.normal,
        };
        self.width_resolved(text, style, medium, advances)
    }

    #[inline]
    fn width_resolved(
        &self,
        text: &str,
        style: TextStyle,
        medium: bool,
        advances: &[f32; 95],
    ) -> f32 {
        // Single-pass ASCII fast path (no UTF-8 decoding or per-char size multiply).
        let bytes = text.as_bytes();
        let mut sum = 0.0_f32;
        let mut count = 0_i32;
        let mut all_ascii = true;
        for &b in bytes {
            let idx = b.wrapping_sub(32);
            if idx < 95 {
                sum += advances[idx as usize];
                count += 1;
            } else if b >= 128 {
                all_ascii = false;
                break;
            }
        }
        if all_ascii {
            return sum * style.size + (count - 1).max(0) as f32 * style.letter_spacing;
        }

        // Non-ASCII fallback: one advance per grapheme so combining marks and
        // joined emoji are not counted twice.
        let mut g_count = 0_i32;
        let mut width = 0.0_f32;
        let visible = |c: char| {
            !c.is_control()
                && !matches!(
                    c,
                    '\u{00ad}' | '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{2060}' | '\u{feff}'
                )
        };
        let mut add = |ch: char, wide: bool| {
            let code = ch as usize;
            width += if wide {
                style.size
            } else if ch == '•' {
                let family = match style.family {
                    FontFamily::Serif => 1,
                    FontFamily::Monospace => 2,
                    _ => 0,
                };
                self.bullet[family][usize::from(medium)] * style.size
            } else if (32..127).contains(&code) {
                advances[code - 32] * style.size
            } else {
                style.size * 0.6
            };
            g_count += 1;
        };
        for grapheme in text.graphemes(true) {
            let columns = UnicodeWidthStr::width(grapheme);
            if columns > 0
                && let Some(ch) = grapheme.chars().find(|c| visible(*c))
            {
                add(ch, columns >= 2);
            }
        }
        width + (g_count - 1).max(0) as f32 * style.letter_spacing
    }
}
