mod cli;
mod config;
mod doctor;
mod hypr;
mod output;
mod overlay;
mod pixels;
mod session;
#[cfg(test)]
mod tests;
use anyhow::{Context, Result, anyhow, bail, ensure};
use overlay::Overlay;
use pixels::{Image, Rect};
use std::time::Instant;
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::*,
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::{
        wp_cursor_shape_device_v1 as cursor, wp_cursor_shape_manager_v1 as cursors,
    },
    viewporter::client::{wp_viewport, wp_viewporter},
};
use wayland_protocols_wlr::{
    layer_shell::v1::client::{zwlr_layer_shell_v1 as shell, zwlr_layer_surface_v1 as layer},
    screencopy::v1::client::{
        zwlr_screencopy_frame_v1 as frame, zwlr_screencopy_manager_v1 as copy,
    },
};
type Layer = layer::ZwlrLayerSurfaceV1;
type Q = QueueHandle<App>;
type Capture = (Rect, Vec<(Rect, Image)>);
struct Output {
    id: u32,
    output: wl_output::WlOutput,
    name: String,
    rect: Rect,
    image: Option<Image>,
    ready: bool,
    overlay: Option<Overlay>,
}
struct App {
    compositor: wl_compositor::WlCompositor,
    sub: wl_subcompositor::WlSubcompositor,
    shm: wl_shm::WlShm,
    shell: shell::ZwlrLayerShellV1,
    vp: wp_viewporter::WpViewporter,
    cursor: Option<cursor::WpCursorShapeDeviceV1>,
    style: config::Style,
    threshold: i32,
    error: Option<anyhow::Error>,
    outputs: Vec<Output>,
    // A transparent, immutable 1x1 root stretched by viewporter for live selection.
    live_root: Option<Image>,
    windows: Vec<Rect>,
    mode: String,
    focus: Option<usize>,
    pos: (i32, i32),
    start: Option<(i32, i32)>,
    selection: Option<Rect>,
    done: bool,
    dirty: bool,
}
fn select(
    mode: &str,
    pos: (i32, i32),
    start: Option<(i32, i32)>,
    windows: &[Rect],
    threshold: i32,
) -> Option<Rect> {
    let (x, y) = pos;
    if let Some((a, b)) =
        start.filter(|(a, b)| mode != "window" && (x - a).abs().max((y - b).abs()) >= threshold)
    {
        Some(Rect::new(
            a.min(x),
            b.min(y),
            (x - a).abs().max(1),
            (y - b).abs().max(1),
        ))
    } else {
        windows.iter().copied().find(|r| r.inside(pos))
    }
}
impl App {
    fn motion(&mut self, x: f64, y: f64) {
        if let Some(i) = self.focus {
            let r = self.outputs[i].rect;
            self.pos = (r.x + x.floor() as i32, r.y + y.floor() as i32);
            self.update()
        }
    }
    fn update(&mut self) {
        let next = select(
            &self.mode,
            self.pos,
            self.start,
            &self.windows,
            self.threshold,
        );
        self.dirty |= self.selection != next;
        self.selection = next;
    }
    fn redraw(&mut self) {
        for out in &mut self.outputs {
            if let Some(o) = &mut out.overlay
                && o.shown
            {
                o.draw(out.rect, self.selection)
            }
        }
        self.dirty = false;
    }
    fn cancel(&mut self) {
        self.done = true;
        self.selection = None
    }
    fn check(&mut self) -> Result<()> {
        if let Some(e) = self.error.take() {
            return Err(e);
        }
        Ok(())
    }
    fn frame(
        &mut self,
        p: &frame::ZwlrScreencopyFrameV1,
        e: frame::Event,
        i: usize,
        q: &Q,
    ) -> Result<()> {
        match e {
            frame::Event::Buffer {
                format: WEnum::Value(fmt),
                width,
                height,
                stride,
            } => {
                let img = Image::new(self, q, fmt, width, height, stride)?;
                p.copy(&img.buffer);
                self.outputs[i].image = Some(img);
            }
            frame::Event::Flags {
                flags: WEnum::Value(f),
            } if f.is_empty() => {}
            frame::Event::Ready { .. } => {
                self.outputs[i].ready = true;
                p.destroy()
            }
            frame::Event::Failed => {
                bail!("screencopy failed; check compositor permissions and output availability")
            }
            _ => bail!("unsupported screencopy event or buffer format: {e:?}"),
        }
        Ok(())
    }
}
macro_rules! events {
    ($obj:ty,$ev:ty,$data:ty,|$a:ident,$p:ident,$e:ident,$d:ident,$q:ident| $body:block)=>{
        impl Dispatch<$obj,$data> for App {
            fn event($a:&mut Self,$p:&$obj,$e:$ev,$d:&$data,_:&Connection,$q:&Q) $body
        }
    }
}
events!(
    wl_registry::WlRegistry,
    wl_registry::Event,
    GlobalListContents,
    |a, _p, e, _d, _q| {
        let changed = match e {
            wl_registry::Event::Global { interface, .. } => interface == "wl_output",
            wl_registry::Event::GlobalRemove { name } => a.outputs.iter().any(|o| o.id == name),
            _ => false,
        };
        if changed {
            a.error = Some(anyhow!("monitor layout changed; retry the capture"));
        }
    }
);
events!(
    wl_output::WlOutput,
    wl_output::Event,
    usize,
    |a, _p, e, i, _q| {
        if let wl_output::Event::Name { name } = e {
            a.outputs[*i].name = name
        }
    }
);
events!(
    frame::ZwlrScreencopyFrameV1,
    frame::Event,
    usize,
    |a, p, e, i, q| {
        if a.error.is_none() {
            a.error = a.frame(p, e, *i, q).err()
        }
    }
);
events!(Layer, layer::Event, usize, |a, p, e, i, _q| {
    let out = &mut a.outputs[*i];
    let Some(o) = out.overlay.as_mut() else {
        return;
    };
    match e {
        layer::Event::Configure {
            serial,
            width,
            height,
        } => {
            p.ack_configure(serial);
            let r = out.rect;
            if (width as i32, height as i32) != (r.w, r.h) {
                a.error = Some(anyhow!("{} resized during selection; retry", out.name));
                return;
            }
            if !o.shown {
                let Some(img) = out.image.as_ref().or(a.live_root.as_ref()) else {
                    a.error = Some(anyhow!("missing captured frame"));
                    return;
                };
                o.view.set_destination(r.w, r.h);
                o.root.attach(Some(&img.buffer), 0, 0);
                o.root.damage(0, 0, r.w, r.h);
                o.shown = true;
                a.dirty = true;
            }
        }
        layer::Event::Closed => a.cancel(),
        _ => {}
    }
});
events!(
    wl_keyboard::WlKeyboard,
    wl_keyboard::Event,
    (),
    |a, _p, e, _d, _q| {
        if let wl_keyboard::Event::Key {
            key: 1,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = e
        {
            a.cancel()
        }
    }
);
events!(
    wl_pointer::WlPointer,
    wl_pointer::Event,
    (),
    |a, _p, e, _d, _q| {
        use wl_pointer::{ButtonState::*, Event::*};
        if a.done || a.mode == "smoke" {
            return;
        }
        match e {
            Enter {
                surface,
                surface_x,
                surface_y,
                serial,
            } => {
                if let Some(cursor) = &a.cursor {
                    cursor.set_shape(
                        serial,
                        match a.style.cursor {
                            config::Cursor::Crosshair => cursor::Shape::Crosshair,
                            config::Cursor::Default => cursor::Shape::Default,
                            config::Cursor::Pointer => cursor::Shape::Pointer,
                        },
                    );
                }
                a.focus = a
                    .outputs
                    .iter()
                    .position(|o| o.overlay.as_ref().is_some_and(|v| v.root == surface));
                a.motion(surface_x, surface_y);
            }
            Motion {
                surface_x,
                surface_y,
                ..
            } => a.motion(surface_x, surface_y),
            Button {
                button: 273,
                state: WEnum::Value(Pressed),
                ..
            } => a.cancel(),
            Button {
                button: 272,
                state: WEnum::Value(Pressed),
                ..
            } => {
                a.start = Some(a.pos);
                a.update()
            }
            Button {
                button: 272,
                state: WEnum::Value(Released),
                ..
            } if a.start.is_some() => {
                if a.selection.is_some() {
                    a.done = true
                } else {
                    a.start = None
                }
            }
            _ => {}
        }
    }
);
events!(
    wl_buffer::WlBuffer,
    wl_buffer::Event,
    (),
    |a, p, _e, _d, _q| {
        for out in &mut a.outputs {
            if let Some(o) = &mut out.overlay {
                a.dirty |= o.release(p)
            }
        }
    }
);
macro_rules! noop {($($t:ty),*)=>{$(delegate_noop!(App:ignore $t);)*}}
noop!(
    wl_compositor::WlCompositor,
    wl_subcompositor::WlSubcompositor,
    wl_subsurface::WlSubsurface,
    wl_region::WlRegion,
    wl_surface::WlSurface,
    wl_shm::WlShm,
    wl_shm_pool::WlShmPool,
    wl_seat::WlSeat,
    wp_viewport::WpViewport,
    wp_viewporter::WpViewporter,
    shell::ZwlrLayerShellV1,
    copy::ZwlrScreencopyManagerV1,
    cursors::WpCursorShapeManagerV1,
    cursor::WpCursorShapeDeviceV1
);

fn desktop(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|a, b| {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        Rect::new(
            x,
            y,
            (a.x + a.w).max(b.x + b.w) - x,
            (a.y + a.h).max(b.y + b.h) - y,
        )
    })
}
// Screencopy already returns desktop-oriented frames, unlike Hyprland mode sizes.
fn oriented_size(width: usize, height: usize, transform: u64) -> Result<(usize, usize)> {
    match transform {
        0 | 2 | 4 | 6 => Ok((width, height)),
        1 | 3 | 5 | 7 => Ok((height, width)),
        _ => bail!("unknown output transform {transform}"),
    }
}
fn geometry(o: &Output, m: &serde_json::Value) -> Result<Rect> {
    let scale = m["scale"]
        .as_f64()
        .filter(|v| v.is_finite() && *v >= 0.1)
        .context("invalid monitor scale")?;
    let expected = oriented_size(
        m["width"].as_u64().context("missing width")? as usize,
        m["height"].as_u64().context("missing height")? as usize,
        m["transform"].as_u64().context("missing transform")?,
    )?;
    if let Some(img) = &o.image {
        ensure!(
            (img.w, img.h) == expected,
            "unexpected screencopy dimensions on {}",
            o.name
        );
    }
    let r = Rect::new(
        i32::try_from(m["x"].as_i64().context("missing output x")?)?,
        i32::try_from(m["y"].as_i64().context("missing output y")?)?,
        (expected.0 as f64 / scale).round() as i32,
        (expected.1 as f64 / scale).round() as i32,
    );
    ensure!(
        (1..=65536).contains(&r.w)
            && (1..=65536).contains(&r.h)
            && r.x.unsigned_abs() < 1000000
            && r.y.unsigned_abs() < 1000000,
        "invalid output geometry"
    );
    Ok(r)
}
fn capture(
    session: &session::Session,
    mode: &str,
    live: bool,
    monitor: Option<&str>,
    style: config::Style,
    threshold: i32,
) -> Result<Option<Capture>> {
    let t = Instant::now();
    let trace = std::env::var_os("FREEZE_TRACE").is_some();
    let direct = matches!(mode, "full" | "focused" | "active");
    let request = mode.to_owned();
    let ipc = session.clone();
    let layout = std::thread::spawn(move || hypr::layout(&ipc, &request));
    let conn = session
        .wayland()
        .context("connecting to Wayland; run freeze-shot --doctor inside Hyprland")?;
    let (globals, mut queue) =
        registry_queue_init::<App>(&conn).context("reading Wayland registry")?;
    doctor::check(&globals, live)?;
    let q = &queue.handle();
    let cursor = if direct {
        None
    } else {
        let seat: wl_seat::WlSeat = globals.bind(q, 1..=5, ())?;
        let pointer = seat.get_pointer(q, ());
        let _keyboard = seat.get_keyboard(q, ());
        let manager: Option<cursors::WpCursorShapeManagerV1> = globals.bind(q, 1..=1, ()).ok();
        manager.map(|m| m.get_pointer(&pointer, q, ()))
    };
    let mut a = App {
        compositor: globals.bind(q, 1..=4, ())?,
        sub: globals.bind(q, 1..=1, ())?,
        shm: globals.bind(q, 1..=1, ())?,
        shell: globals.bind(q, 1..=3, ())?,
        vp: globals.bind(q, 1..=1, ())?,
        cursor,
        style,
        threshold,
        error: None,
        outputs: vec![],
        live_root: None,
        windows: vec![],
        mode: mode.into(),
        focus: None,
        pos: (0, 0),
        start: None,
        selection: None,
        done: false,
        dirty: false,
    };
    for g in globals
        .contents()
        .clone_list()
        .iter()
        .filter(|g| g.interface == "wl_output")
    {
        ensure!(g.version >= 4, "wl_output v4 required for monitor names");
        let output = globals.registry().bind(g.name, 4, q, a.outputs.len());
        a.outputs.push(Output {
            id: g.name,
            output,
            name: String::new(),
            rect: Rect::default(),
            image: None,
            ready: false,
            overlay: None,
        });
    }
    ensure!(!a.outputs.is_empty(), "no Wayland outputs");
    // Frozen frames normally deliver wl_output.name along with screencopy events.
    if live || monitor.is_some() {
        queue.roundtrip(&mut a)?;
        a.check()?;
    }
    if let Some(name) = monitor {
        ensure!(
            a.outputs.iter().any(|o| o.name == name),
            "unknown monitor {name}; see --doctor"
        );
    }
    if live {
        // New memfds are zero-filled: transparent ARGB, no desktop pixels read.
        a.live_root = Some(Image::new(&a, q, wl_shm::Format::Argb8888, 1, 1, 4)?);
    } else {
        let copier: copy::ZwlrScreencopyManagerV1 = globals.bind(q, 1..=1, ())?;
        for (i, o) in a.outputs.iter_mut().enumerate() {
            if monitor.is_some_and(|name| name != o.name) {
                o.ready = true;
                continue;
            }
            copier.capture_output(0, &o.output, q, i);
        }
        while !a.outputs.iter().all(|o| o.ready) {
            queue.blocking_dispatch(&mut a)?;
            a.check()?;
        }
        if trace {
            eprintln!("captured {:?}", t.elapsed())
        }
    }
    let hypr::Layout {
        monitors,
        boxes,
        active,
    } = layout
        .join()
        .map_err(|_| anyhow!("layout worker failed"))?
        .context("Hyprland IPC unavailable; run freeze-shot --doctor")?;
    ensure!(
        mode != "window" || !boxes.is_empty(),
        "no selectable windows"
    );
    a.windows = boxes;
    let mut focused = None;
    for i in 0..a.outputs.len() {
        let o = &mut a.outputs[i];
        if monitor.is_some_and(|name| name != o.name) {
            continue;
        }
        let m = monitors
            .iter()
            .find(|m| m["name"] == o.name)
            .with_context(|| format!("{} missing from Hyprland layout", o.name))?;
        ensure!(
            live || o.image.is_some(),
            "screencopy did not deliver a buffer"
        );
        o.rect = geometry(o, m)?;
        // Window boxes come first. Empty space only selects a monitor in select mode.
        if mode == "select" {
            a.windows.push(o.rect);
        }
        if m["focused"] == true {
            focused = Some(o.rect)
        }
        if !direct {
            a.outputs[i].overlay = Some(Overlay::new(&a, q, i)?);
        }
    }
    if direct {
        let bounds = desktop(
            a.outputs
                .iter()
                .filter(|o| o.image.is_some())
                .map(|o| o.rect),
        )
        .context("no matching output")?;
        a.selection = match mode {
            "active" => active.and_then(|r| r.clip(bounds)),
            "focused" => focused,
            _ => Some(bounds),
        };
        ensure!(a.selection.is_some(), "no {mode} target available");
        a.done = true;
    }
    let mut shown = false;
    while !a.done {
        queue.blocking_dispatch(&mut a)?;
        a.check()?;
        if a.done {
            break;
        }
        if a.dirty {
            a.redraw();
            queue.flush()?;
        }
        if !shown
            && a.outputs
                .iter()
                .filter_map(|o| o.overlay.as_ref())
                .all(|v| v.shown)
        {
            shown = true;
            if trace {
                eprintln!(
                    "overlay submitted {:?}, {} boxes",
                    t.elapsed(),
                    a.windows.len()
                )
            }
            if mode == "smoke" {
                queue.roundtrip(&mut a)?;
                a.check()?;
                let r = a
                    .outputs
                    .iter()
                    .find(|o| o.image.is_some())
                    .context("no smoke output")?
                    .rect;
                a.selection = Some(Rect::new(r.x, r.y, 32, 32));
                a.redraw();
                queue.roundtrip(&mut a)?;
                a.check()?;
                break;
            }
        }
    }
    let Some(sel) = a.selection else {
        return Ok(None);
    };
    let frames = a
        .outputs
        .iter_mut()
        .filter_map(|o| {
            if let Some(v) = o.overlay.take() {
                v.layer.destroy();
                v.root.destroy();
            }
            Some((o.rect, o.image.take()?))
        })
        .collect();
    // A recorder can start as soon as it reads stdout. Have the compositor
    // process the layer removals before handing off the geometry.
    if !direct {
        queue.roundtrip(&mut a)?;
        a.check()?;
    }
    Ok(Some((sel, frames)))
}
fn main() -> std::process::ExitCode {
    match cli::run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("freeze-shot: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
