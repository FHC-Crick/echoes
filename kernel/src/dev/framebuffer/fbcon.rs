use core::sync::atomic::{AtomicUsize, Ordering};

use super::unifont::{GLYPH_H, GLYPH_W};
use super::{lock_framebuffer_and_then, put_char_at};

static TTY_LINE: spin::Once<usize> = spin::Once::new();
static TTY_COLUMN: spin::Once<usize> = spin::Once::new();

static TTY_CURSOR: (AtomicUsize, AtomicUsize) = (AtomicUsize::new(0), AtomicUsize::new(0));

fn tty_scroll() {
    lock_framebuffer_and_then(|fb| {
        let info = fb.info();
        let row_bytes = info.stride * info.bytes_per_pixel;
        let shift = GLYPH_H * row_bytes;
        let total = info.height * row_bytes;
        let buf = fb.buffer_mut();
        buf.copy_within(shift..total, 0);
        buf[total - shift..total].fill(0);
    });
}

fn tty_cursor_step() {
    let mut x = TTY_CURSOR.0.load(Ordering::Relaxed);
    let mut y = TTY_CURSOR.1.load(Ordering::Relaxed);
    let (&line, &col) = (TTY_LINE.get().unwrap(), TTY_COLUMN.get().unwrap());
    x += 1;
    if x >= line {
        x = 0;
        y += 1;
    }
    if y >= col {
        y = col - 1;
        tty_scroll();
    }
    TTY_CURSOR.0.store(x, Ordering::Relaxed);
    TTY_CURSOR.1.store(y, Ordering::Relaxed);
}

fn put_char_at_cell(cell_x: usize, cell_y: usize, ch: char) {
    let (&line, &col) = (TTY_LINE.get().unwrap(), TTY_COLUMN.get().unwrap());
    if !(0..line).contains(&cell_x) || !(0..col).contains(&cell_y) {
        return;
    }
    put_char_at(cell_x * GLYPH_W, cell_y * GLYPH_H, ch);
}

fn tty_newline() {
    let col = *TTY_COLUMN.get().unwrap();
    let mut y = TTY_CURSOR.1.load(Ordering::Relaxed);
    TTY_CURSOR.0.store(0, Ordering::Relaxed);
    y += 1;
    if y >= col {
        y = col - 1;
        tty_scroll();
    }
    TTY_CURSOR.1.store(y, Ordering::Relaxed);
}

pub fn put_str(s: &str) {
    // TTY size is only known after init; nothing to draw before that.
    if TTY_LINE.get().is_none() {
        return;
    }
    for c in s.chars() {
        put_char(c);
    }
}

pub fn put_char(ch: char) {
    match ch {
        '\r' => TTY_CURSOR.0.store(0, Ordering::Relaxed),
        '\n' => tty_newline(),
        _ => {
            let x = TTY_CURSOR.0.load(Ordering::Relaxed);
            let y = TTY_CURSOR.1.load(Ordering::Relaxed);
            put_char_at_cell(x, y, ch);
            tty_cursor_step();
        }
    }
}

pub fn init() {
    setup_fbcon_info();
    put_str("Hello world from framebuffer!");
}

fn setup_fbcon_info() {
    let info = lock_framebuffer_and_then(|fb| fb.info());
    TTY_LINE.call_once(|| info.width / GLYPH_W);
    TTY_COLUMN.call_once(|| info.height / GLYPH_H);
    log::info!("framebuffer: {:#?}", info);
    log::info!(
        "framebuffer tty size: {}x{} cells",
        TTY_LINE.get().unwrap(),
        TTY_COLUMN.get().unwrap()
    );
}
