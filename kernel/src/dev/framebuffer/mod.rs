use bootloader_api::info::{FrameBuffer, PixelFormat};

pub mod fbcon;
mod unifont;

pub static FRAMEBUFFER: spin::Mutex<Option<FrameBuffer>> = spin::Mutex::new(None);

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn from_u32(v: u32) -> Self {
        Self {
            r: (v >> 16) as u8,
            g: (v >> 8) as u8,
            b: v as u8,
        }
    }
}

pub fn put_pixel(x: usize, y: usize, color: Rgb) {
    lock_framebuffer_and_then(|fb| {
        let info = fb.info();
        let buf = fb.buffer_mut();
        let off = (y * info.stride + x) * info.bytes_per_pixel;
        let pixel = &mut buf[off..(off + info.bytes_per_pixel)];

        match info.pixel_format {
            PixelFormat::Bgr => {
                pixel[..3].copy_from_slice(&[color.b, color.g, color.r]);
            }
            PixelFormat::Rgb => {
                pixel[..3].copy_from_slice(&[color.r, color.g, color.b]);
            }
            _ => {
                log::warn!(
                    "unsupported framebuffer pixel format: {:?}",
                    info.pixel_format
                );
                return;
            }
        }
        pixel[3..].fill(0xff);
    });
}

#[allow(dead_code)]
pub fn fill_rectangle(start_x: usize, start_y: usize, width: usize, height: usize, color: Rgb) {
    lock_framebuffer_and_then(|fb| {
        let info = fb.info();
        let bpp = info.bytes_per_pixel;
        let pixel: [u8; 4] = match info.pixel_format {
            PixelFormat::Bgr => [color.b, color.g, color.r, 0xff],
            PixelFormat::Rgb => [color.r, color.g, color.b, 0xff],
            _ => {
                log::warn!(
                    "unsupported framebuffer pixel format: {:?}",
                    info.pixel_format
                );
                return;
            }
        };
        if bpp > pixel.len() {
            return;
        }
        let pixel = &pixel[..bpp];

        let x0 = start_x.min(info.width);
        let x1 = start_x.saturating_add(width).min(info.width);
        let y0 = start_y.min(info.height);
        let y1 = start_y.saturating_add(height).min(info.height);
        let buf = fb.buffer_mut();
        for y in y0..y1 {
            let row_start = (y * info.stride + x0) * bpp;
            let row_end = (y * info.stride + x1) * bpp;
            for p in buf[row_start..row_end].chunks_exact_mut(bpp) {
                p.copy_from_slice(pixel);
            }
        }
    });
}

fn put_char_at(x: usize, y: usize, ch: char) {
    if lock_framebuffer_and_then(|fb| {
        !(0..fb.info().width).contains(&x) || !(0..fb.info().height).contains(&y)
    }) {
        return;
    }
    let glyphs = unifont::glyph(ch);

    for (j, pixel) in glyphs.iter().enumerate() {
        let mut tmp_pixel = *pixel;
        for i in 0..16 {
            if tmp_pixel & 0x8000 != 0 {
                put_pixel(x + i, y + j, Rgb::from_u32(0xaaaaaa));
            } else {
                put_pixel(x + i, y + j, Rgb::from_u32(0x000000));
            }
            tmp_pixel <<= 1;
        }
    }
}

pub fn init(fb: FrameBuffer) {
    *FRAMEBUFFER.lock() = Some(fb);
    clear_screen();
    fbcon::init();
}

fn clear_screen() {
    lock_framebuffer_and_then(|fb| {
        fb.buffer_mut().fill(0);
    });
}

#[allow(dead_code)]
fn example_ebu_colorbar() {
    let colors = [
        Rgb::from_u32(0xffffff),
        Rgb::from_u32(0xffff00),
        Rgb::from_u32(0x00ffff),
        Rgb::from_u32(0x00ff00),
        Rgb::from_u32(0xff00ff),
        Rgb::from_u32(0xff0000),
        Rgb::from_u32(0x0000ff),
        Rgb::from_u32(0x000000),
    ];

    let (mut w, mut h) = (0, 0);
    lock_framebuffer_and_then(|fb| {
        let info = fb.info();
        (w, h) = (info.width / 8, info.height);
    });
    for (i, &color) in colors.iter().enumerate() {
        fill_rectangle(w * i, 0, w, h, color);
    }
}

fn lock_framebuffer_and_then<F, R>(f: F) -> R
where
    F: FnOnce(&mut FrameBuffer) -> R,
{
    let mut guard = FRAMEBUFFER.lock();
    let fb = guard.as_mut().expect("Framebuffer not initialized");
    f(fb)
}
