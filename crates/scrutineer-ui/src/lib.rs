// egui 0.31's `Stroke::new` takes `impl Into<f32>`, triggering Rust 1.100+'s
// `float_literal_f32_fallback` lint on `Stroke::new(1.0, ...)`.
#![allow(unknown_lints, float_literal_f32_fallback)]

pub mod app_ui;
pub mod components;
pub mod copy;
pub mod dyno;
pub mod filters;
pub mod fonts;
pub mod gamepad;
pub mod icons;
pub mod motion;
pub mod specs;
pub mod theme;

pub use app_ui::{
    DriveStatus, LibraryTab, Preferences, ScrutineerUi, Section, UiAction, UiSnapshot, UpdateStatus,
};
pub use copy::{txt, txtf};
pub use fonts::{install_fonts, semibold_family};
pub use gamepad::{GamepadInput, NavAction};
pub use theme::{Motion, Palette, Radius, Spacing, ThemeMode, TypeScale, apply_theme};
