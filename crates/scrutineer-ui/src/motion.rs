//! Motion system: eased, time-based animations that cost nothing when idle.
//!
//! egui's built-in `animate_*` helpers are linear and start at their target the first
//! time an id is seen, so nothing ever "appears". These helpers keep a little state
//! per id in egui's temp memory, ease it, and request a repaint only while something
//! is actually moving. With reduce motion on (see [`set_reduced`]) every helper returns
//! its end state immediately.

use egui::{Color32, Context, Id, Rect, Vec2};

/// Page change: fade plus a short slide (seconds).
pub const PAGE: f32 = 0.22;
/// Selection indicators gliding between options.
pub const GLIDE: f32 = 0.26;
/// Cards and panels appearing.
pub const APPEAR: f32 = 0.32;
/// Delay between consecutive items in a staggered reveal.
pub const STAGGER: f32 = 0.035;
/// Image crossfade when a picture changes.
pub const CROSSFADE: f32 = 0.35;

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Ease out with a small overshoot: for things that "land" (selection pills, sheets).
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 0.9;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

#[derive(Clone, Copy)]
struct Reduced(bool);

/// Set once per frame from the user's "Reduce motion" preference.
pub fn set_reduced(ctx: &Context, reduced: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("motion_reduced"), Reduced(reduced)));
}

pub fn reduced(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Reduced>(Id::new("motion_reduced")))
        .is_some_and(|r| r.0)
}

fn now(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}

/// Progress 0..1 of an animation that started at `start`, requesting a repaint while
/// it runs.
fn progress(ctx: &Context, start: f64, delay: f32, duration: f32) -> f32 {
    if duration <= 0.0 {
        return 1.0;
    }
    let t = ((now(ctx) - start) as f32 - delay) / duration;
    if t < 1.0 {
        ctx.request_repaint();
    }
    t.clamp(0.0, 1.0)
}

#[derive(Clone, Copy)]
struct GlideState {
    from: f32,
    to: f32,
    start: f64,
}

/// A value that eases towards `target` whenever the target changes. The first call
/// snaps (nothing to animate from).
pub fn glide(ctx: &Context, id: Id, target: f32, duration: f32) -> f32 {
    glide_with(ctx, id, target, duration, ease_out_cubic)
}

pub fn glide_with(ctx: &Context, id: Id, target: f32, duration: f32, ease: fn(f32) -> f32) -> f32 {
    if reduced(ctx) {
        ctx.data_mut(|d| d.remove::<GlideState>(id));
        return target;
    }
    let t_now = now(ctx);
    let mut st = ctx
        .data(|d| d.get_temp::<GlideState>(id))
        .unwrap_or(GlideState {
            from: target,
            to: target,
            start: t_now - f64::from(duration),
        });
    if st.to != target {
        // Retarget from wherever we are now, so interrupted glides stay smooth.
        let current = sample(ctx, &st, duration, ease);
        st = GlideState {
            from: current,
            to: target,
            start: t_now,
        };
        ctx.data_mut(|d| d.insert_temp(id, st));
    } else if !ctx.data(|d| d.get_temp::<GlideState>(id).is_some()) {
        ctx.data_mut(|d| d.insert_temp(id, st));
    }
    sample(ctx, &st, duration, ease)
}

fn sample(ctx: &Context, st: &GlideState, duration: f32, ease: fn(f32) -> f32) -> f32 {
    let t = progress(ctx, st.start, 0.0, duration);
    st.from + (st.to - st.from) * ease(t)
}

/// [`glide`] for a rectangle (selection pills, sliding indicators).
pub fn glide_rect(ctx: &Context, id: Id, target: Rect, duration: f32) -> Rect {
    let f = |k: &str, v: f32| glide_with(ctx, id.with(k), v, duration, ease_out_back);
    Rect::from_min_max(
        egui::pos2(f("x0", target.min.x), f("y0", target.min.y)),
        egui::pos2(f("x1", target.max.x), f("y1", target.max.y)),
    )
}

/// [`glide_rect`] measured from `origin` (e.g. the top-left of the row of options),
/// so scrolling or moving the container moves the result rigidly; only a change of
/// the target *within* the container animates.
pub fn glide_rect_in(
    ctx: &Context,
    id: Id,
    target: Rect,
    origin: egui::Pos2,
    duration: f32,
) -> Rect {
    glide_rect(ctx, id, target.translate(-origin.to_vec2()), duration).translate(origin.to_vec2())
}

/// [`glide`] for a colour (per channel, in sRGB; fine for short tints).
pub fn glide_color(ctx: &Context, id: Id, target: Color32, duration: f32) -> Color32 {
    let [r, g, b, a] = target.to_array();
    let f = |k: &str, v: u8| glide(ctx, id.with(k), f32::from(v), duration).round() as u8;
    Color32::from_rgba_premultiplied(f("r", r), f("g", g), f("b", b), f("a", a))
}

#[derive(Clone, Copy)]
struct Appear {
    start: f64,
    /// Frame number this id was last shown, to restart after it was hidden.
    last_frame: u64,
}

/// 0→1 the first time `id` is shown (and again after it was hidden for a frame or
/// more), after `delay` seconds. Use with [`STAGGER`] × index for staggered reveals.
pub fn appear(ctx: &Context, id: Id, delay: f32, duration: f32) -> f32 {
    if reduced(ctx) {
        return 1.0;
    }
    let frame = ctx.cumulative_pass_nr();
    let t_now = now(ctx);
    let st = ctx
        .data(|d| d.get_temp::<Appear>(id))
        .filter(|a| a.last_frame + 1 >= frame)
        .map(|a| Appear {
            last_frame: frame,
            ..a
        })
        .unwrap_or(Appear {
            start: t_now,
            last_frame: frame,
        });
    ctx.data_mut(|d| d.insert_temp(id, st));
    ease_out_cubic(progress(ctx, st.start, delay, duration))
}

/// Restart every [`appear`] under `id` (e.g. when a dialog reopens).
pub fn restart(ctx: &Context, id: Id) {
    ctx.data_mut(|d| d.remove::<Appear>(id));
}

#[derive(Clone)]
struct Crossfade<T: Clone> {
    current: T,
    previous: Option<T>,
    start: f64,
}

/// Crossfade between values of `T` (e.g. textures): returns `(previous, current,
/// t)` where `t` goes 0→1 after `value` changes. `previous` is `None` once settled.
pub fn crossfade<T: Clone + PartialEq + Send + Sync + 'static>(
    ctx: &Context,
    id: Id,
    value: T,
    duration: f32,
) -> (Option<T>, T, f32) {
    let t_now = now(ctx);
    let mut st = ctx
        .data(|d| d.get_temp::<Crossfade<T>>(id))
        .unwrap_or(Crossfade {
            current: value.clone(),
            previous: None,
            start: t_now - f64::from(duration),
        });
    if st.current != value {
        st = Crossfade {
            previous: Some(st.current.clone()),
            current: value,
            start: t_now,
        };
    }
    let t = if reduced(ctx) {
        1.0
    } else {
        ease_in_out_cubic(progress(ctx, st.start, 0.0, duration))
    };
    if t >= 1.0 {
        st.previous = None;
    }
    ctx.data_mut(|d| d.insert_temp(id, st.clone()));
    (st.previous, st.current, t)
}

/// Seconds since `id` was first seen continuously; for looping effects (pulses,
/// shimmer) that the caller keeps alive with `request_repaint` only while needed.
pub fn clock(ctx: &Context) -> f32 {
    now(ctx) as f32
}

/// Hover lift: raises `rect` by up to `height` points while `hovered` and paints a soft
/// shadow under it. Returns the rect to paint the card in.
pub fn lift(
    ui: &egui::Ui,
    id: Id,
    hovered: bool,
    rect: Rect,
    height: f32,
    rounding: egui::CornerRadius,
) -> Rect {
    let h = glide(
        ui.ctx(),
        id.with("lift"),
        if hovered { 1.0 } else { 0.0 },
        0.18,
    );
    let lifted = rect.translate(Vec2::new(0.0, -height * h));
    if h > 0.01 {
        let shadow = egui::epaint::Shadow {
            offset: [0, (2.0 + 6.0 * h) as i8],
            blur: (4.0 + 18.0 * h) as u8,
            spread: 0,
            color: Color32::from_black_alpha((90.0 * h) as u8),
        };
        ui.painter().add(shadow.as_shape(lifted, rounding));
    }
    lifted
}

/// Stagger order of a grid cell from its position in the visible area, so whatever
/// is on screen reveals top-left first.
pub fn grid_order(clip: Rect, cell: Rect) -> f32 {
    let row = ((cell.top() - clip.top()).max(0.0) / cell.height().max(1.0)).floor();
    let col = ((cell.left() - clip.left()).max(0.0) / cell.width().max(1.0)).floor();
    (row * 2.0 + col).min(24.0)
}

/// Offset for something that slides in from `distance` below while appearing.
pub fn rise(t: f32, distance: f32) -> Vec2 {
    Vec2::new(0.0, (1.0 - t) * distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easings_hit_their_ends() {
        for f in [ease_out_cubic, ease_in_out_cubic, ease_out_back] {
            assert!(f(0.0).abs() < 1e-5);
            assert!((f(1.0) - 1.0).abs() < 1e-5);
        }
        assert!(ease_out_back(0.7) > 1.0, "back easing overshoots");
    }

    fn frame(ctx: &Context, t: f64, mut f: impl FnMut(&Context)) {
        let input = egui::RawInput {
            time: Some(t),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| f(ctx));
    }

    #[test]
    fn glide_eases_to_new_targets_and_snaps_when_reduced() {
        let ctx = Context::default();
        let id = Id::new("g");
        let mut v = 0.0;
        frame(&ctx, 0.0, |c| v = glide(c, id, 10.0, 1.0));
        assert_eq!(v, 10.0, "first call snaps");
        frame(&ctx, 1.0, |c| v = glide(c, id, 20.0, 1.0));
        assert_eq!(v, 10.0, "starts from the old value");
        frame(&ctx, 1.5, |c| v = glide(c, id, 20.0, 1.0));
        assert!(v > 15.0 && v < 20.0, "eased past halfway: {v}");
        frame(&ctx, 2.5, |c| v = glide(c, id, 20.0, 1.0));
        assert_eq!(v, 20.0);
        frame(&ctx, 3.0, |c| {
            set_reduced(c, true);
            v = glide(c, id, 0.0, 1.0);
        });
        assert_eq!(v, 0.0);
    }

    #[test]
    fn glide_rect_in_follows_its_container_rigidly() {
        let ctx = Context::default();
        let id = Id::new("pill");
        let cell = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(100.0, 40.0));
        let mut r = Rect::NOTHING;
        frame(&ctx, 0.0, |c| {
            r = glide_rect_in(c, id, cell, egui::Pos2::ZERO, 1.0)
        });
        assert_eq!(r, cell);
        // Scrolled by 250 points: the pill moves with its row at once.
        let scroll = Vec2::new(0.0, -250.0);
        frame(&ctx, 0.1, |c| {
            r = glide_rect_in(
                c,
                id,
                cell.translate(scroll),
                egui::Pos2::ZERO + scroll,
                1.0,
            )
        });
        assert_eq!(r, cell.translate(scroll));
        // Selecting the next cell in the row does animate.
        let next = cell.translate(Vec2::new(110.0, 0.0) + scroll);
        frame(&ctx, 0.2, |c| {
            r = glide_rect_in(c, id, next, egui::Pos2::ZERO + scroll, 1.0)
        });
        assert_eq!(r, cell.translate(scroll), "starts where it was");
    }

    #[test]
    fn appear_restarts_after_being_hidden() {
        let ctx = Context::default();
        let id = Id::new("a");
        let mut v = 0.0;
        frame(&ctx, 0.0, |c| v = appear(c, id, 0.0, 1.0));
        assert_eq!(v, 0.0);
        frame(&ctx, 2.0, |c| v = appear(c, id, 0.0, 1.0));
        assert_eq!(v, 1.0);
        frame(&ctx, 3.0, |_| {});
        frame(&ctx, 4.0, |c| v = appear(c, id, 0.0, 1.0));
        assert_eq!(v, 0.0, "hidden for a frame: plays again");
    }

    #[test]
    fn crossfade_reports_previous_until_done() {
        let ctx = Context::default();
        let id = Id::new("x");
        let mut r = (None, 0, 0.0);
        frame(&ctx, 0.0, |c| r = crossfade(c, id, 1, 1.0));
        assert_eq!((r.0, r.1, r.2), (None, 1, 1.0));
        frame(&ctx, 1.0, |c| r = crossfade(c, id, 2, 1.0));
        assert_eq!((r.0, r.1), (Some(1), 2));
        frame(&ctx, 3.0, |c| r = crossfade(c, id, 2, 1.0));
        assert_eq!((r.0, r.2), (None, 1.0));
    }
}
