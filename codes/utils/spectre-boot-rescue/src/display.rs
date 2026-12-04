// SPDX-License-Identifier: GPL-3.0-only
//! Direct `/dev/fb0` 16bpp/32bpp framebuffer renderer with built-in 8x8 ASCII bitmap font.
//! Never touches `/sys/class/vtconsole/vtcon*/bind` so OLED panels remain stable.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;

use crate::os_ffi;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FbBitfield {
    pub offset: u32,
    pub length: u32,
    pub msb_right: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FbFixScreeninfo {
    id: [u8; 16],
    smem_start: usize,
    smem_len: u32,
    type_: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    line_length: u32,
    mmio_start: usize,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

impl Default for FbFixScreeninfo {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FbVarScreeninfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    nonstd: u32,
    activate: u32,
    height: u32,
    width: u32,
    accel_flags: u32,
    pixclock: u32,
    left_margin: u32,
    right_margin: u32,
    upper_margin: u32,
    lower_margin: u32,
    hsync_len: u32,
    vsync_len: u32,
    sync: u32,
    vmode: u32,
    rotate: u32,
    colorspace: u32,
    reserved: [u32; 4],
}

impl Default for FbVarScreeninfo {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

/// Pixel geometry & channel layout for a 16bpp or 32bpp framebuffer surface.
#[derive(Debug, Clone, Copy)]
pub struct PixelFormat {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub bpp: u32,
    pub xoffset: u32,
    pub yoffset: u32,
    pub red: FbBitfield,
    pub green: FbBitfield,
    pub blue: FbBitfield,
}

impl PixelFormat {
    pub fn pack_rgb(&self, r: u8, g: u8, b: u8) -> u32 {
        let pack_ch = |val: u8, bf: FbBitfield| -> u32 {
            if bf.length == 0 {
                return 0;
            }
            let len = bf.length.min(8);
            let shifted = (val as u32) >> (8 - len);
            shifted << bf.offset
        };
        let alpha = if self.bpp == 32 { 0xFFu32 << 24 } else { 0 };
        alpha
            | pack_ch(r, self.red)
            | pack_ch(g, self.green)
            | pack_ch(b, self.blue)
    }

    pub fn font_scale(&self) -> u32 {
        if self.width >= 900 {
            3
        } else if self.width >= 480 {
            2
        } else {
            1
        }
    }
}

/// Mutable software canvas supporting 32bpp and 16bpp rendering.
pub struct Canvas<'a> {
    pub buf: &'a mut [u8],
    pub fmt: PixelFormat,
}

impl<'a> Canvas<'a> {
    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        self.fill_rect(0, 0, self.fmt.width, self.fmt.height, r, g, b);
    }

    pub fn fill_rect(&mut self, x: u32, y: u32, w: u32, h: u32, r: u8, g: u8, b: u8) {
        let x0 = x.min(self.fmt.width);
        let y0 = y.min(self.fmt.height);
        let x1 = x.saturating_add(w).min(self.fmt.width);
        let y1 = y.saturating_add(h).min(self.fmt.height);
        let pixel = self.fmt.pack_rgb(r, g, b);
        let bytes_pp = (self.fmt.bpp / 8) as usize;
        if bytes_pp != 2 && bytes_pp != 4 {
            return;
        }
        let px_bytes = pixel.to_le_bytes();
        for py in y0..y1 {
            let row_off = ((py + self.fmt.yoffset) as usize) * (self.fmt.stride as usize);
            for px in x0..x1 {
                let off = row_off + ((px + self.fmt.xoffset) as usize) * bytes_pp;
                if off + bytes_pp <= self.buf.len() {
                    self.buf[off..off + bytes_pp].copy_from_slice(&px_bytes[..bytes_pp]);
                }
            }
        }
    }

    pub fn draw_char(
        &mut self,
        x: u32,
        y: u32,
        ch: char,
        scale: u32,
        fg: (u8, u8, u8),
        bg: Option<(u8, u8, u8)>,
    ) {
        let glyph = glyph_8x8(ch);
        let fg_px = self.fmt.pack_rgb(fg.0, fg.1, fg.2);
        let bg_px = bg.map(|c| self.fmt.pack_rgb(c.0, c.1, c.2));
        let bytes_pp = (self.fmt.bpp / 8) as usize;
        if bytes_pp != 2 && bytes_pp != 4 {
            return;
        }
        let fg_bytes = fg_px.to_le_bytes();
        let bg_bytes = bg_px.map(|p| p.to_le_bytes());

        for (row, &bits) in glyph.iter().enumerate() {
            for col in 0..8u32 {
                let on = (bits & (0x80 >> col)) != 0;
                let px_bytes = if on {
                    Some(&fg_bytes[..bytes_pp])
                } else {
                    bg_bytes.as_ref().map(|b| &b[..bytes_pp])
                };
                let Some(src) = px_bytes else {
                    continue;
                };
                for sy in 0..scale {
                    let py = y + (row as u32) * scale + sy;
                    if py >= self.fmt.height {
                        continue;
                    }
                    let row_off =
                        ((py + self.fmt.yoffset) as usize) * (self.fmt.stride as usize);
                    for sx in 0..scale {
                        let px = x + col * scale + sx;
                        if px >= self.fmt.width {
                            continue;
                        }
                        let off = row_off + ((px + self.fmt.xoffset) as usize) * bytes_pp;
                        if off + bytes_pp <= self.buf.len() {
                            self.buf[off..off + bytes_pp].copy_from_slice(src);
                        }
                    }
                }
            }
        }
    }

    pub fn draw_text(
        &mut self,
        x: u32,
        y: u32,
        text: &str,
        scale: u32,
        fg: (u8, u8, u8),
        bg: Option<(u8, u8, u8)>,
    ) {
        let step = 8 * scale;
        let mut cx = x;
        for ch in text.chars() {
            if cx + step > self.fmt.width {
                break;
            }
            self.draw_char(cx, y, ch, scale, fg, bg);
            cx += step;
        }
    }

    pub fn draw_wrapped_lines(
        &mut self,
        x: u32,
        mut y: u32,
        max_width: u32,
        text: &str,
        scale: u32,
        fg: (u8, u8, u8),
        max_lines: usize,
    ) -> u32 {
        let char_w = 8 * scale;
        let line_h = 10 * scale;
        let cols = (max_width / char_w).max(1) as usize;
        let mut drawn = 0usize;

        for raw_line in text.lines() {
            let mut remaining = raw_line;
            if remaining.is_empty() {
                y += line_h;
                drawn += 1;
                if drawn >= max_lines {
                    break;
                }
                continue;
            }
            while !remaining.is_empty() && drawn < max_lines {
                let take = remaining
                    .char_indices()
                    .nth(cols)
                    .map_or(remaining.len(), |(idx, _)| idx);
                self.draw_text(x, y, &remaining[..take], scale, fg, None);
                remaining = &remaining[take..];
                y += line_h;
                drawn += 1;
            }
            if drawn >= max_lines {
                break;
            }
        }
        y
    }
}

/// Memory-mapped Linux `/dev/fb0` framebuffer device.
pub struct Framebuffer {
    _file: File,
    ptr: *mut u8,
    len: usize,
    pub fmt: PixelFormat,
}

impl Framebuffer {
    /// Opens `/dev/fb0` without modifying `/sys/class/vtconsole/vtcon*/bind`.
    pub fn open_fb0() -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open("/dev/fb0")?;
        let mut fix = FbFixScreeninfo::default();
        let mut var = FbVarScreeninfo::default();
        os_ffi::ioctl_arg(file.as_raw_fd(), os_ffi::FBIOGET_FSCREENINFO, &mut fix)?;
        os_ffi::ioctl_arg(file.as_raw_fd(), os_ffi::FBIOGET_VSCREENINFO, &mut var)?;

        if var.bits_per_pixel != 32 && var.bits_per_pixel != 16 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("unsupported framebuffer bpp {}", var.bits_per_pixel),
            ));
        }

        let map_len = (fix.smem_len as usize)
            .max((var.yres_virtual.max(var.yres) as usize) * (fix.line_length as usize));
        let ptr = os_ffi::linux_mmap_rw(file.as_raw_fd(), map_len)?;

        // Default RGB offsets if kernel leaves bitfields zeroed on simplefb.
        let (red, green, blue) = if var.red.length == 0 && var.bits_per_pixel == 32 {
            (
                FbBitfield { offset: 16, length: 8, msb_right: 0 },
                FbBitfield { offset: 8, length: 8, msb_right: 0 },
                FbBitfield { offset: 0, length: 8, msb_right: 0 },
            )
        } else if var.red.length == 0 && var.bits_per_pixel == 16 {
            (
                FbBitfield { offset: 11, length: 5, msb_right: 0 },
                FbBitfield { offset: 5, length: 6, msb_right: 0 },
                FbBitfield { offset: 0, length: 5, msb_right: 0 },
            )
        } else {
            (var.red, var.green, var.blue)
        };

        Ok(Self {
            _file: file,
            ptr,
            len: map_len,
            fmt: PixelFormat {
                width: var.xres,
                height: var.yres,
                stride: fix.line_length,
                bpp: var.bits_per_pixel,
                xoffset: var.xoffset,
                yoffset: var.yoffset,
                red,
                green,
                blue,
            },
        })
    }

    pub fn canvas(&mut self) -> Canvas<'_> {
        let slice = unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) };
        Canvas {
            buf: slice,
            fmt: self.fmt,
        }
    }
}

impl Drop for Framebuffer {
    fn drop(&mut self) {
        os_ffi::linux_munmap(self.ptr, self.len);
    }
}

/// Interactive rescue screen menu actions.
pub const RESCUE_MENU_ITEMS: [&str; 4] = [
    "Reboot to Fastboot",
    "Reboot to Phone",
    "Reboot to Recovery",
    "Power Off",
];

/// Data rendered onto the device framebuffer and tty1 console.
pub struct RescueDisplayState<'a> {
    pub stage: &'a str,
    pub code: &'a str,
    pub title: &'a str,
    pub reason: &'a str,
    pub gadget_mode: &'a str,
    pub luns: &'a [String],
    pub log_tail: &'a str,
    pub status_line: &'a str,
    pub selected_idx: usize,
}

/// Renders the rescue UI onto `/dev/fb0` (if present) and prints a concise summary to
/// `/dev/tty1` and `/dev/kmsg`.
pub fn render_rescue_screen(fb: Option<&mut Framebuffer>, state: &RescueDisplayState<'_>) {
    if let Some(fb_dev) = fb {
        let mut canvas = fb_dev.canvas();
        draw_rescue_canvas(&mut canvas, state);
    }
    write_tty_and_kmsg(state);
}

/// Pure software renderer for testing and direct framebuffer output.
pub fn draw_rescue_canvas(canvas: &mut Canvas<'_>, state: &RescueDisplayState<'_>) {
    let w = canvas.fmt.width;
    let h = canvas.fmt.height;
    let scale = canvas.fmt.font_scale();
    let pad = 8 * scale;
    let line_h = 10 * scale;

    // Dark slate background
    canvas.clear(14, 18, 24);

    // Top crimson header bar
    let header_h = line_h * 3;
    canvas.fill_rect(0, 0, w, header_h, 158, 28, 36);
    canvas.draw_text(
        pad,
        pad / 2,
        "SPECTREOS BOOT RESCUE",
        scale,
        (255, 255, 255),
        None,
    );
    let sub = format!("STAGE: {}  CODE: {}", state.stage, state.code);
    canvas.draw_text(pad, pad / 2 + line_h, &sub, scale, (255, 220, 210), None);

    let mut y = header_h + pad;
    canvas.draw_text(pad, y, state.title, scale, (255, 200, 90), None);
    y += line_h + scale * 2;
    y = canvas.draw_wrapped_lines(
        pad,
        y,
        w.saturating_sub(pad * 2),
        state.reason,
        scale,
        (230, 235, 242),
        8,
    );

    y += scale * 4;
    canvas.fill_rect(pad, y, w.saturating_sub(pad * 2), 2, 55, 65, 80);
    y += scale * 4;

    canvas.draw_text(
        pad,
        y,
        &format!("USB UMS: {}", state.gadget_mode),
        scale,
        (120, 225, 165),
        None,
    );
    y += line_h;
    for lun_line in state.luns.iter().take(4) {
        y = canvas.draw_wrapped_lines(
            pad,
            y,
            w.saturating_sub(pad * 2),
            lun_line,
            scale,
            (190, 205, 220),
            2,
        );
    }

    y += scale * 3;
    let usb_help = "USB CMD.TXT: reboot-fastboot | reboot-phone | poweroff | swap-kernel";
    y = canvas.draw_wrapped_lines(
        pad,
        y,
        w.saturating_sub(pad * 2),
        usb_help,
        scale,
        (150, 190, 245),
        3,
    );

    if !state.status_line.is_empty() {
        y += scale * 2;
        y = canvas.draw_wrapped_lines(
            pad,
            y,
            w.saturating_sub(pad * 2),
            state.status_line,
            scale,
            (255, 230, 120),
            3,
        );
    }

    // Reserve space for the bottom button menu; fill middle space with recent boot log tail.
    let menu_height = line_h * 6 + pad;
    let menu_top = h.saturating_sub(menu_height).max(y + pad);
    if !state.log_tail.is_empty() && menu_top > y + line_h * 2 + pad {
        y += scale * 3;
        canvas.fill_rect(pad, y, w.saturating_sub(pad * 2), 2, 55, 65, 80);
        y += scale * 3;
        let log_scale = scale.saturating_sub(1).max(1);
        let log_line_h = 10 * log_scale;
        canvas.draw_text(
            pad,
            y,
            "RECENT BOOT LOG:",
            log_scale,
            (130, 210, 255),
            None,
        );
        y += log_line_h + log_scale;
        let avail_h = menu_top.saturating_sub(y + pad);
        let max_log_lines = (avail_h / log_line_h) as usize;
        if max_log_lines > 0 {
            let _ = canvas.draw_wrapped_lines(
                pad,
                y,
                w.saturating_sub(pad * 2),
                state.log_tail,
                log_scale,
                (195, 205, 215),
                max_log_lines,
            );
        }
    }

    // Bottom button menu
    canvas.fill_rect(
        pad,
        menu_top.saturating_sub(scale * 3),
        w.saturating_sub(pad * 2),
        2,
        55,
        65,
        80,
    );
    canvas.draw_text(
        pad,
        menu_top,
        "[VOL+/VOL-] Select   [POWER] Execute",
        scale,
        (180, 190, 205),
        None,
    );
    let mut my = menu_top + line_h + scale * 2;
    for (idx, item) in RESCUE_MENU_ITEMS.iter().enumerate() {
        let selected = idx == state.selected_idx;
        if selected {
            canvas.fill_rect(
                pad,
                my.saturating_sub(2),
                w.saturating_sub(pad * 2),
                line_h,
                40,
                110,
                195,
            );
        }
        let label = if selected {
            format!("> {}", item)
        } else {
            format!("  {}", item)
        };
        let fg = if selected {
            (255, 255, 255)
        } else {
            (210, 215, 225)
        };
        canvas.draw_text(pad + 2, my, &label, scale, fg, None);
        my += line_h + scale;
    }
}

fn write_tty_and_kmsg(state: &RescueDisplayState<'_>) {
    let summary = format!(
        "\x1b[2J\x1b[H\x1b[1;31m=== SPECTREOS BOOT RESCUE ({}) ===\x1b[0m\n\
         Code: {} | Title: {}\n\
         Reason: {}\n\
         USB Gadget: {}\n\
         Status: {}\n\
         Selected: [{}] {}\n",
        state.stage,
        state.code,
        state.title,
        state.reason,
        state.gadget_mode,
        state.status_line,
        state.selected_idx,
        RESCUE_MENU_ITEMS
            .get(state.selected_idx)
            .copied()
            .unwrap_or("")
    );
    if let Ok(mut tty) = OpenOptions::new().write(true).open("/dev/tty1") {
        let _ = tty.write_all(summary.as_bytes());
    }
    if let Ok(mut kmsg) = OpenOptions::new().write(true).open("/dev/kmsg") {
        let _ = writeln!(
            kmsg,
            "spectre-boot-rescue: stage={} code={} title={} gadget={}",
            state.stage, state.code, state.title, state.gadget_mode
        );
    }
}

/// Built-in crisp 8x8 monochrome bitmap font for ASCII 32..=126 (MSB left).
pub fn glyph_8x8(ch: char) -> [u8; 8] {
    let code = ch as u32;
    if !(32..=126).contains(&code) {
        return FONT_8X8[('?' as usize) - 32];
    }
    FONT_8X8[(code as usize) - 32]
}

#[rustfmt::skip]
const FONT_8X8: [[u8; 8]; 95] = [
    [0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00], // ' ' (32)
    [0x18,0x18,0x18,0x18,0x18,0x00,0x18,0x00], // '!'
    [0x6C,0x6C,0x24,0x00,0x00,0x00,0x00,0x00], // '"'
    [0x24,0x7E,0x24,0x24,0x7E,0x24,0x00,0x00], // '#'
    [0x18,0x3E,0x58,0x3C,0x1A,0x7C,0x18,0x00], // '$'
    [0x62,0x64,0x08,0x10,0x26,0x46,0x00,0x00], // '%'
    [0x30,0x48,0x30,0x4A,0x44,0x3A,0x00,0x00], // '&'
    [0x18,0x18,0x30,0x00,0x00,0x00,0x00,0x00], // '''
    [0x0C,0x18,0x30,0x30,0x30,0x18,0x0C,0x00], // '('
    [0x30,0x18,0x0C,0x0C,0x0C,0x18,0x30,0x00], // ')'
    [0x00,0x66,0x3C,0xFF,0x3C,0x66,0x00,0x00], // '*'
    [0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00], // '+'
    [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x30], // ','
    [0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00], // '-'
    [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00], // '.'
    [0x02,0x04,0x08,0x10,0x20,0x40,0x00,0x00], // '/'
    [0x3C,0x66,0x6E,0x76,0x66,0x3C,0x00,0x00], // '0'
    [0x18,0x38,0x18,0x18,0x18,0x7E,0x00,0x00], // '1'
    [0x3C,0x66,0x0C,0x18,0x30,0x7E,0x00,0x00], // '2'
    [0x3C,0x66,0x1C,0x06,0x66,0x3C,0x00,0x00], // '3'
    [0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x00,0x00], // '4'
    [0x7E,0x60,0x7C,0x06,0x66,0x3C,0x00,0x00], // '5'
    [0x1C,0x30,0x7C,0x66,0x66,0x3C,0x00,0x00], // '6'
    [0x7E,0x06,0x0C,0x18,0x30,0x30,0x00,0x00], // '7'
    [0x3C,0x66,0x3C,0x66,0x66,0x3C,0x00,0x00], // '8'
    [0x3C,0x66,0x66,0x3E,0x0C,0x38,0x00,0x00], // '9'
    [0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00], // ':'
    [0x00,0x18,0x18,0x00,0x18,0x18,0x30,0x00], // ';'
    [0x0C,0x18,0x30,0x60,0x30,0x18,0x0C,0x00], // '<'
    [0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00], // '='
    [0x30,0x18,0x0C,0x06,0x0C,0x18,0x30,0x00], // '>'
    [0x3C,0x66,0x0C,0x18,0x18,0x00,0x18,0x00], // '?'
    [0x3C,0x42,0x5E,0x56,0x5C,0x40,0x3C,0x00], // '@'
    [0x18,0x3C,0x66,0x7E,0x66,0x66,0x00,0x00], // 'A'
    [0x7C,0x66,0x7C,0x66,0x66,0x7C,0x00,0x00], // 'B'
    [0x3C,0x66,0x60,0x60,0x66,0x3C,0x00,0x00], // 'C'
    [0x78,0x6C,0x66,0x66,0x6C,0x78,0x00,0x00], // 'D'
    [0x7E,0x60,0x78,0x60,0x60,0x7E,0x00,0x00], // 'E'
    [0x7E,0x60,0x78,0x60,0x60,0x60,0x00,0x00], // 'F'
    [0x3C,0x66,0x60,0x6E,0x66,0x3E,0x00,0x00], // 'G'
    [0x66,0x66,0x7E,0x66,0x66,0x66,0x00,0x00], // 'H'
    [0x3C,0x18,0x18,0x18,0x18,0x3C,0x00,0x00], // 'I'
    [0x1E,0x0C,0x0C,0x0C,0x6C,0x38,0x00,0x00], // 'J'
    [0x66,0x6C,0x78,0x6C,0x66,0x66,0x00,0x00], // 'K'
    [0x60,0x60,0x60,0x60,0x60,0x7E,0x00,0x00], // 'L'
    [0x63,0x77,0x7F,0x6B,0x63,0x63,0x00,0x00], // 'M'
    [0x66,0x76,0x7E,0x6E,0x66,0x66,0x00,0x00], // 'N'
    [0x3C,0x66,0x66,0x66,0x66,0x3C,0x00,0x00], // 'O'
    [0x7C,0x66,0x66,0x7C,0x60,0x60,0x00,0x00], // 'P'
    [0x3C,0x66,0x66,0x6E,0x6C,0x36,0x00,0x00], // 'Q'
    [0x7C,0x66,0x66,0x7C,0x6C,0x66,0x00,0x00], // 'R'
    [0x3C,0x60,0x3C,0x06,0x66,0x3C,0x00,0x00], // 'S'
    [0x7E,0x18,0x18,0x18,0x18,0x18,0x00,0x00], // 'T'
    [0x66,0x66,0x66,0x66,0x66,0x3C,0x00,0x00], // 'U'
    [0x66,0x66,0x66,0x66,0x3C,0x18,0x00,0x00], // 'V'
    [0x63,0x63,0x6B,0x7F,0x77,0x63,0x00,0x00], // 'W'
    [0x66,0x3C,0x18,0x18,0x3C,0x66,0x00,0x00], // 'X'
    [0x66,0x66,0x3C,0x18,0x18,0x18,0x00,0x00], // 'Y'
    [0x7E,0x0C,0x18,0x30,0x60,0x7E,0x00,0x00], // 'Z'
    [0x3C,0x30,0x30,0x30,0x30,0x3C,0x00,0x00], // '['
    [0x40,0x20,0x10,0x08,0x04,0x02,0x00,0x00], // '\'
    [0x3C,0x0C,0x0C,0x0C,0x0C,0x3C,0x00,0x00], // ']'
    [0x18,0x3C,0x66,0x00,0x00,0x00,0x00,0x00], // '^'
    [0x00,0x00,0x00,0x00,0x00,0x00,0x7E,0x00], // '_'
    [0x30,0x18,0x0C,0x00,0x00,0x00,0x00,0x00], // '`'
    [0x00,0x00,0x3C,0x06,0x3E,0x66,0x3E,0x00], // 'a'
    [0x60,0x60,0x7C,0x66,0x66,0x66,0x7C,0x00], // 'b'
    [0x00,0x00,0x3C,0x66,0x60,0x66,0x3C,0x00], // 'c'
    [0x06,0x06,0x3E,0x66,0x66,0x66,0x3E,0x00], // 'd'
    [0x00,0x00,0x3C,0x66,0x7E,0x60,0x3C,0x00], // 'e'
    [0x1C,0x30,0x7C,0x30,0x30,0x30,0x30,0x00], // 'f'
    [0x00,0x00,0x3E,0x66,0x66,0x3E,0x06,0x3C], // 'g'
    [0x60,0x60,0x7C,0x66,0x66,0x66,0x66,0x00], // 'h'
    [0x18,0x00,0x38,0x18,0x18,0x18,0x3C,0x00], // 'i'
    [0x0C,0x00,0x1C,0x0C,0x0C,0x6C,0x38,0x00], // 'j'
    [0x60,0x60,0x66,0x6C,0x78,0x6C,0x66,0x00], // 'k'
    [0x38,0x18,0x18,0x18,0x18,0x18,0x3C,0x00], // 'l'
    [0x00,0x00,0x66,0x7F,0x7F,0x6B,0x63,0x00], // 'm'
    [0x00,0x00,0x7C,0x66,0x66,0x66,0x66,0x00], // 'n'
    [0x00,0x00,0x3C,0x66,0x66,0x66,0x3C,0x00], // 'o'
    [0x00,0x00,0x7C,0x66,0x66,0x7C,0x60,0x60], // 'p'
    [0x00,0x00,0x3E,0x66,0x66,0x3E,0x06,0x06], // 'q'
    [0x00,0x00,0x6C,0x76,0x60,0x60,0x60,0x00], // 'r'
    [0x00,0x00,0x3E,0x60,0x3C,0x06,0x7C,0x00], // 's'
    [0x30,0x30,0x7C,0x30,0x30,0x34,0x18,0x00], // 't'
    [0x00,0x00,0x66,0x66,0x66,0x66,0x3E,0x00], // 'u'
    [0x00,0x00,0x66,0x66,0x66,0x3C,0x18,0x00], // 'v'
    [0x00,0x00,0x63,0x6B,0x7F,0x3E,0x36,0x00], // 'w'
    [0x00,0x00,0x66,0x3C,0x18,0x3C,0x66,0x00], // 'x'
    [0x00,0x00,0x66,0x66,0x66,0x3E,0x06,0x3C], // 'y'
    [0x00,0x00,0x7E,0x0C,0x18,0x30,0x7E,0x00], // 'z'
    [0x1C,0x30,0x30,0x60,0x30,0x30,0x1C,0x00], // '{'
    [0x18,0x18,0x18,0x18,0x18,0x18,0x18,0x00], // '|'
    [0x38,0x0C,0x0C,0x06,0x0C,0x0C,0x38,0x00], // '}'
    [0x36,0x6C,0x00,0x00,0x00,0x00,0x00,0x00], // '~'
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_renders_32bpp_and_16bpp_and_scales_pixel4a() {
        let fmt32 = PixelFormat {
            width: 1080,
            height: 600,
            stride: 1080 * 4,
            bpp: 32,
            xoffset: 0,
            yoffset: 0,
            red: FbBitfield { offset: 16, length: 8, msb_right: 0 },
            green: FbBitfield { offset: 8, length: 8, msb_right: 0 },
            blue: FbBitfield { offset: 0, length: 8, msb_right: 0 },
        };
        assert_eq!(fmt32.font_scale(), 3);
        let mut buf = vec![0u8; (fmt32.stride * fmt32.height) as usize];
        let mut c = Canvas { buf: &mut buf, fmt: fmt32 };
        let state = RescueDisplayState {
            stage: "stage1",
            code: "TEST",
            title: "Boot Failure",
            reason: "Root partition timed out",
            gadget_mode: "FunctionFS",
            luns: &["LUN 0: SPECTRE_DBG".to_string()],
            log_tail: "[stage1] sample diagnostic line\n[dmesg] kernel ok",
            status_line: "Waiting for host",
            selected_idx: 0,
        };
        draw_rescue_canvas(&mut c, &state);
        // Header bar pixel (0, 0) should be crimson (158, 28, 36)
        assert_eq!(buf[0], 36);
        assert_eq!(buf[1], 28);
        assert_eq!(buf[2], 158);
        assert_eq!(buf[3], 255);

        // 16bpp RGB565 check
        let fmt16 = PixelFormat {
            width: 480,
            height: 320,
            stride: 480 * 2,
            bpp: 16,
            xoffset: 0,
            yoffset: 0,
            red: FbBitfield { offset: 11, length: 5, msb_right: 0 },
            green: FbBitfield { offset: 5, length: 6, msb_right: 0 },
            blue: FbBitfield { offset: 0, length: 5, msb_right: 0 },
        };
        assert_eq!(fmt16.font_scale(), 2);
        let mut buf16 = vec![0u8; (fmt16.stride * fmt16.height) as usize];
        let mut c16 = Canvas { buf: &mut buf16, fmt: fmt16 };
        c16.fill_rect(0, 0, 10, 10, 255, 0, 0);
        assert_eq!(u16::from_le_bytes([buf16[0], buf16[1]]), 0xF800);
    }
}
