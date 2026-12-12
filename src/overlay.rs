use super::*;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

use config::Style;

// A single logical-pixel mask is scaled as one unit. Independent subsurfaces
// can round their positions and sizes differently at fractional output scales.
struct Mask {
    image: Image,
    busy: bool,
    last: Option<Rect>,
}
pub struct Overlay {
    pub root: wl_surface::WlSurface,
    pub layer: Layer,
    pub view: WpViewport,
    pub shown: bool,
    surface: wl_surface::WlSurface,
    _sub: wl_subsurface::WlSubsurface,
    masks: [Mask; 2],
    style: Style,
    current: Option<Rect>,
    pending: bool,
}

// Each row is dim | border | clear | border | dim. Only rewrite spans whose
// color changed since this particular back buffer was last displayed.
fn cuts(r: Rect, y: i32, border: i32) -> [usize; 4] {
    if y < r.y || y >= r.y + r.h {
        return [0; 4];
    }
    let left = r.x as usize;
    let right = (r.x + r.w) as usize;
    if y < r.y + border || y >= r.y + r.h - border || r.w <= 2 * border {
        [left, right, right, right]
    } else {
        [left, left + border as usize, right - border as usize, right]
    }
}
fn paint(data: &mut [u8], width: usize, old: Option<Rect>, new: Rect, style: Style) {
    let (pixels, tail) = data.as_chunks_mut::<4>();
    debug_assert!(tail.is_empty());
    if old.is_none() {
        pixels.fill(style.dim.to_ne_bytes())
    }
    let old = old.unwrap_or_default();
    let colors = [style.dim, style.border, 0, style.border, style.dim];
    for y in old.y.min(new.y)..(old.y + old.h).max(new.y + new.h) {
        let prev = cuts(old, y, style.width);
        let next = cuts(new, y, style.width);
        if prev == next {
            continue;
        }
        let row = &mut pixels[y as usize * width..][..width];
        let (mut i, mut j, mut x) = (0, 0, 0);
        while i < 4 || j < 4 {
            let a = prev.get(i).copied().unwrap_or(usize::MAX);
            let b = next.get(j).copied().unwrap_or(usize::MAX);
            let end = a.min(b);
            if colors[i] != colors[j] {
                row[x..end].fill(colors[j].to_ne_bytes())
            }
            i += usize::from(a == end);
            j += usize::from(b == end);
            x = end;
        }
    }
}
impl Overlay {
    pub fn new(app: &App, q: &Q, i: usize) -> anyhow::Result<Self> {
        let root = app.compositor.create_surface(q, ());
        let layer = app.shell.get_layer_surface(
            &root,
            Some(&app.outputs[i].output),
            shell::Layer::Overlay,
            "selection".into(),
            q,
            i,
        );
        use layer::{Anchor, KeyboardInteractivity};
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_exclusive_zone(-1);
        let view = app.vp.get_viewport(&root, q, ());
        let empty = app.compositor.create_region(q, ());
        let surface = app.compositor.create_surface(q, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        let sub = app.sub.get_subsurface(&surface, &root, q, ());
        root.commit();
        let r = app.outputs[i].rect;
        let mask = || -> anyhow::Result<Mask> {
            Ok(Mask {
                image: Image::new(
                    app,
                    q,
                    wl_shm::Format::Argb8888,
                    r.w as u32,
                    r.h as u32,
                    r.w as u32 * 4,
                )?,
                busy: false,
                last: None,
            })
        };
        Ok(Self {
            root,
            layer,
            view,
            surface,
            _sub: sub,
            masks: [mask()?, mask()?],
            style: app.style,
            current: None,
            pending: false,
            shown: false,
        })
    }
    pub fn release(&mut self, buffer: &wl_buffer::WlBuffer) -> bool {
        if let Some(mask) = self.masks.iter_mut().find(|m| m.image.buffer == *buffer) {
            mask.busy = false;
            return self.pending;
        }
        false
    }
    pub fn draw(&mut self, r: Rect, sel: Option<Rect>) {
        let next = sel
            .and_then(|s| s.clip(r))
            .map(|c| Rect::new(c.x - r.x, c.y - r.y, c.w, c.h))
            .unwrap_or_default();
        self.pending = false;
        if self.current == Some(next) {
            return;
        }
        let Some(mask) = self.masks.iter_mut().find(|m| !m.busy) else {
            self.pending = true;
            return;
        };
        paint(
            &mut mask.image.data,
            r.w as usize,
            mask.last,
            next,
            self.style,
        );
        mask.last = Some(next);
        mask.busy = true;
        self.surface.attach(Some(&mask.image.buffer), 0, 0);
        // Damage is relative to the last committed surface, not the back buffer.
        if let Some(prev) = self.current {
            for b in [prev, next] {
                if b.w > 0 {
                    self.surface.damage(b.x, b.y, b.w, b.h)
                }
            }
        } else {
            self.surface.damage(0, 0, r.w, r.h)
        }
        self.current = Some(next);
        self.surface.commit();
        self.root.commit();
    }
}

#[test]
fn moving_mask_has_no_trailing_edges() {
    let style = config::Config::defaults().unwrap().validate().unwrap();
    let mut data = vec![0; 32 * 24 * 4];
    let mut last = None;
    for r in [
        Rect::new(2, 3, 20, 14),
        Rect::new(4, 4, 12, 9),
        Rect::new(11, 2, 21, 22),
        Rect::new(3, 3, 1, 2),
        Rect::default(),
    ] {
        paint(&mut data, 32, last, r, style);
        for y in 0..24 {
            for x in 0..32 {
                let color = if !r.inside((x, y)) {
                    style.dim
                } else if x - r.x < 3 || y - r.y < 3 || r.x + r.w - x <= 3 || r.y + r.h - y <= 3 {
                    style.border
                } else {
                    0
                };
                let n = (y * 32 + x) as usize * 4;
                assert_eq!(&data[n..n + 4], &color.to_ne_bytes(), "{x},{y} {r:?}");
            }
        }
        last = Some(r);
    }
}
