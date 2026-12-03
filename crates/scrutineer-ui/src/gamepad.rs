use std::time::{Duration, Instant};

use gilrs::{Axis, Button, EventType, Gilrs};

/// High-level UI navigation actions emitted from a connected gamepad.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NavAction {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Back,
    PrevSection,
    NextSection,
}

const STICK_DEADZONE: f32 = 0.55;
const REPEAT_DELAY: Duration = Duration::from_millis(250);

/// Polls `gilrs` once per frame without blocking and emits directional / button `NavAction`s.
pub struct GamepadInput {
    gilrs: Option<Gilrs>,
    last_dir: Option<(NavAction, Instant)>,
    axis_x: f32,
    axis_y: f32,
}

impl Default for GamepadInput {
    fn default() -> Self {
        Self::new()
    }
}

impl GamepadInput {
    pub fn new() -> Self {
        Self {
            gilrs: Gilrs::new().ok(),
            last_dir: None,
            axis_x: 0.0,
            axis_y: 0.0,
        }
    }

    pub fn is_connected(&self) -> bool {
        self.gilrs
            .as_ref()
            .is_some_and(|g| g.gamepads().any(|(_, gp)| gp.is_connected()))
    }

    pub fn connected_name(&self) -> Option<String> {
        let gilrs = self.gilrs.as_ref()?;
        gilrs
            .gamepads()
            .find(|(_, gp)| gp.is_connected())
            .map(|(_, gp)| gp.name().to_string())
    }

    pub fn poll(&mut self) -> Vec<NavAction> {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return Vec::new();
        };

        let mut actions = Vec::new();
        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                EventType::ButtonPressed(btn, _) => match btn {
                    Button::DPadUp => actions.push(NavAction::Up),
                    Button::DPadDown => actions.push(NavAction::Down),
                    Button::DPadLeft => actions.push(NavAction::Left),
                    Button::DPadRight => actions.push(NavAction::Right),
                    Button::South => actions.push(NavAction::Activate),
                    Button::East => actions.push(NavAction::Back),
                    Button::LeftTrigger => actions.push(NavAction::PrevSection),
                    Button::RightTrigger => actions.push(NavAction::NextSection),
                    _ => {}
                },
                EventType::AxisChanged(Axis::LeftStickX, val, _) => {
                    self.axis_x = val;
                }
                EventType::AxisChanged(Axis::LeftStickY, val, _) => {
                    self.axis_y = val;
                }
                _ => {}
            }
        }

        // Left stick digital direction with 250 ms repeat.
        let stick_dir = if self.axis_y > STICK_DEADZONE {
            Some(NavAction::Up)
        } else if self.axis_y < -STICK_DEADZONE {
            Some(NavAction::Down)
        } else if self.axis_x < -STICK_DEADZONE {
            Some(NavAction::Left)
        } else if self.axis_x > STICK_DEADZONE {
            Some(NavAction::Right)
        } else {
            None
        };

        let now = Instant::now();
        match (stick_dir, self.last_dir) {
            (Some(dir), Some((prev, at))) if dir == prev => {
                if now.duration_since(at) >= REPEAT_DELAY {
                    actions.push(dir);
                    self.last_dir = Some((dir, now));
                }
            }
            (Some(dir), _) => {
                actions.push(dir);
                self.last_dir = Some((dir, now));
            }
            (None, _) => {
                self.last_dir = None;
            }
        }

        actions
    }
}
