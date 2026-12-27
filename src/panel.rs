// Policy kept free of the window system so timing and limits can be tested offline.
use crate::{engine::MAX_DELAY, safety::START};
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Page {
    System,
    #[default]
    File,
    Test,
    Measure,
    Cinema,
}
impl Page {
    pub fn ready(self, count: usize, source: bool, confirm: bool, audible: bool) -> bool {
        count > 0
            && match self {
                Self::File => source,
                Self::System => source && confirm,
                Self::Test => confirm && audible,
                Self::Measure => count >= 2 && source && confirm && audible,
                Self::Cinema => source && confirm,
            }
    }
    pub fn max_volume(self, playing: bool) -> u32 {
        if self == Self::Cinema || playing && self != Self::Measure {
            100
        } else {
            START
        }
    }
}
// Level display of cinema mode, only while its window is in front.
pub const METER_MS: u64 = 100;
// How often the same page looks for speakers that came or went, also only in front.
pub const LOOK_MS: u64 = 2000;
pub fn interval(
    scanning: bool,
    playing: bool,
    foreground: bool,
    detail: bool,
    unsaved: bool,
) -> Option<u64> {
    if scanning {
        Some(100)
    } else if playing {
        Some(if !foreground {
            1000
        } else if detail {
            250
        } else {
            500
        })
    } else if unsaved {
        Some(480)
    } else {
        None
    }
}
pub fn delay_step(old: u32, sign: i32, large: bool) -> u32 {
    old.saturating_add_signed(sign * if large { 20 } else { 1 })
        .min(MAX_DELAY)
}
pub fn volume_step(old: u32, sign: i32, page: Page, playing: bool) -> u32 {
    old.saturating_add_signed(sign)
        .min(page.max_volume(playing))
}
pub fn buffer_step(old: u32, sign: i32) -> u32 {
    const VALUES: [u32; 5] = [30, 60, 100, 150, 200];
    if sign < 0 {
        VALUES.into_iter().rev().find(|v| *v < old).unwrap_or(30)
    } else {
        VALUES.into_iter().find(|v| *v > old).unwrap_or(200)
    }
}
// Windows reports process CPU time in 100 ns units.
pub fn cpu(before: u64, after: u64, elapsed: std::time::Duration, cores: usize) -> Option<f64> {
    if elapsed.is_zero() || cores == 0 {
        return None;
    }
    Some(
        (after.checked_sub(before)? as f64 / 100_000. / elapsed.as_secs_f64() / cores as f64)
            .min(100.),
    )
}
