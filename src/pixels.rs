use super::*;
use anyhow::{Context, Result, bail, ensure};
use memmap2::MmapMut;
use rustix::fs::{MemfdFlags, memfd_create};
use std::fs::File;
use std::io::BufWriter;
use wayland_client::protocol::wl_shm::Format;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn inside(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn clip(self, b: Self) -> Option<Self> {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        let w = (self.x + self.w).min(b.x + b.w) - x;
        let h = (self.y + self.h).min(b.y + b.h) - y;
        (w > 0 && h > 0).then(|| Self::new(x, y, w, h))
    }
}

pub struct Image {
    pub data: MmapMut,
    pub buffer: wl_buffer::WlBuffer,
    pub w: usize,
    pub h: usize,
    stride: usize,
    rgb: bool,
}
impl Image {
    pub fn new(app: &App, q: &Q, fmt: Format, w: u32, h: u32, stride: u32) -> Result<Self> {
        use std::os::fd::AsFd;
        let rgb = match fmt {
            Format::Xrgb8888 | Format::Argb8888 => false,
            Format::Xbgr8888 | Format::Abgr8888 => true,
            _ => bail!("unsupported screencopy format {fmt:?}; use an 8-bit RGB output"),
        };
        let size =
            i32::try_from(u64::from(stride) * u64::from(h)).context("Wayland buffer too large")?;
        ensure!(
            w > 0 && h > 0 && w.checked_mul(4).is_some_and(|row| stride >= row),
            "invalid buffer {w}x{h}, stride {stride}"
        );
        let file = File::from(memfd_create("freeze-shot", MemfdFlags::CLOEXEC)?);
        file.set_len(size as u64)?;
        // Private memfd. Capture pixels are only read after screencopy ready.
        // Overlay masks are only written before attach or after wl_buffer.release.
        let data = unsafe { MmapMut::map_mut(&file)? };
        let pool = app.shm.create_pool(file.as_fd(), size, q, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, stride as i32, fmt, q, ());
        pool.destroy();
        Ok(Self {
            data,
            buffer,
            w: w as usize,
            h: h as usize,
            stride: stride as usize,
            rgb,
        })
    }
}

// Partition on rounded destination edges so adjacent monitors never leave a seam.
// Preserve native pixels for a single monitor, resample only mixed-scale spans.
fn edge(n: i32, scale: f64) -> usize {
    (n as f64 * scale).round() as usize
}
pub fn write_png(
    file: impl std::io::Write,
    selection: Rect,
    frames: &[(Rect, Image)],
) -> Result<()> {
    let scale = frames
        .iter()
        .filter(|(r, _)| r.clip(selection).is_some())
        .map(|(r, i)| i.w as f64 / r.w as f64)
        .reduce(f64::max)
        .context("selection does not intersect any monitor")?;
    let (width, height) = (edge(selection.w, scale), edge(selection.h, scale));
    let len = width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(3))
        .context("oversize crop")?;
    ensure!(
        len > 0 && len <= 1024 * 1024 * 1024,
        "invalid or excessive capture size {width}x{height}"
    );
    let mut output = Vec::new();
    output.try_reserve_exact(len)?;
    output.resize(len, 0);
    for (r, img) in frames {
        let Some(c) = r.clip(selection) else { continue };
        let dx = c.x - selection.x;
        let dy = c.y - selection.y;
        let (x0, x1) = (edge(dx, scale), edge(dx + c.w, scale));
        let (y0, y1) = (edge(dy, scale), edge(dy + c.h, scale));
        let sx = img.w as f64 / r.w as f64;
        let sy = img.h as f64 / r.h as f64;
        let cols: Vec<_> = (0..x1 - x0)
            .map(|x| 4 * (edge(c.x - r.x, sx) + edge(x as i32, sx / scale)).min(img.w - 1))
            .collect();
        for y in y0..y1 {
            let row = (edge(c.y - r.y, sy) + edge((y - y0) as i32, sy / scale)).min(img.h - 1)
                * img.stride;
            let src = &img.data[row..row + img.w * 4];
            let dst = &mut output[(y * width + x0) * 3..(y * width + x1) * 3];
            for (p, &x) in dst.as_chunks_mut::<3>().0.iter_mut().zip(&cols) {
                p.copy_from_slice(&src[x..x + 3]);
                if !img.rgb {
                    p.swap(0, 2)
                }
            }
        }
    }
    let mut sink = BufWriter::new(file);
    let mut enc = png::Encoder::new(&mut sink, width as u32, height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_compression(png::Compression::Fastest);
    let mut writer = enc.write_header()?;
    writer.write_image_data(&output)?;
    writer.finish()?;
    std::io::Write::flush(&mut sink)?;
    Ok(())
}
