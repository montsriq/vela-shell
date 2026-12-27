//! Animation timing for the settings window and its picker.

use crate::*;
use std::{
    sync::{Condvar, Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmFlush, DwmGetCompositionTimingInfo};

pub(crate) const WM_ANIM_TICK: u32 = WM_APP + 10;

/// A 16 ms delay can take two 15.625 ms system ticks.
pub(crate) fn frame_interval_ms(refresh_hz: u32) -> u32 {
    let hz = refresh_hz.max(1);
    ((1000 + hz / 2) / hz).clamp(4, 15)
}

pub(crate) fn nominal_frame_dt(refresh_hz: u32) -> f32 {
    let hz = if refresh_hz == 0 { 60 } else { refresh_hz.clamp(30, 360) };
    1.0 / hz as f32
}

pub(crate) fn step_dt(elapsed_secs: Option<f32>, refresh_hz: u32) -> f32 {
    match elapsed_secs {
        Some(elapsed) if elapsed <= 0.1 => elapsed.clamp(0.001, 0.033),
        _ => nominal_frame_dt(refresh_hz),
    }
}

thread_local! { static LAST: std::cell::Cell<(isize, u64, u32)> = const { std::cell::Cell::new((0, 0, 0)) } }

pub(crate) unsafe fn display_clock(hwnd: HWND) -> (isize, u32) {
    unsafe {
        // The window can be on a different monitor from the one selected on the Display page.
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        // Перечисление режимов не должно занимать время каждого кадра.
        let now = GetTickCount64();
        let (id, at, hz) = LAST.get();
        if hz > 0 && id == monitor as isize && now - at < 1000 {
            return (id, hz);
        }
        let hz = monitor_hz(monitor);
        LAST.set((monitor as isize, now, hz));
        (monitor as isize, hz)
    }
}

unsafe fn monitor_hz(monitor: HMONITOR) -> u32 {
    unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !monitor.is_null() && GetMonitorInfoW(monitor, (&raw mut info).cast()) != 0 {
            let mut dm = display::blank();
            if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) != 0 && dm.dmDisplayFrequency > 1 {
                return dm.dmDisplayFrequency;
            }
        }
        let mut info = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
        // DWM requires a null window handle since Windows 8.1.
        if DwmGetCompositionTimingInfo(null_mut(), &mut info) == 0 && info.rateRefresh.uiDenominator > 0 {
            let rate = info.rateRefresh;
            let hz = (rate.uiNumerator as f64 / rate.uiDenominator as f64).round() as u32;
            if hz > 1 {
                return hz;
            }
        }
        60
    }
}

struct TickGate(AtomicBool);

impl TickGate {
    fn try_post(&self) -> bool {
        !self.0.swap(true, Ordering::Relaxed)
    }

    fn ack(&self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

struct PacerState {
    active: bool,
    stop: bool,
    hwnd: isize,
    fallback_ms: u32,
    monitor: Option<isize>,
    generation: u64,
}

impl PacerState {
    const fn new() -> Self {
        Self { active: false, stop: false, hwnd: 0, fallback_ms: 15, monitor: None, generation: 0 }
    }

    fn bind(&mut self, monitor: isize) -> Option<u64> {
        if self.monitor == Some(monitor) {
            return None;
        }
        self.monitor = Some(monitor);
        self.generation += 1;
        Some(self.generation)
    }
}

static PACER: Mutex<PacerState> = Mutex::new(PacerState::new());
static WAKE: Condvar = Condvar::new();
static TICK_PENDING: TickGate = TickGate(AtomicBool::new(false));

pub(crate) fn display_changed() {
    LAST.set((0, 0, 0));
    PACER.lock().unwrap().monitor = None;
    WAKE.notify_all();
}

fn pace(monitor: isize, generation: u64) {
    let primary = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST) } as isize;
    let mut output = if monitor == 0 || monitor == primary { None } else { winrust_common::frames::output(monitor) };
    // Старое ожидание развёртки не задерживает работу на другом экране.
    let current = |s: &PacerState| !s.stop && s.generation == generation && s.monitor.is_some();
    let mut state = PACER.lock().unwrap();
    loop {
        while !state.active && current(&state) {
            state = WAKE.wait(state).unwrap();
        }
        if !current(&state) {
            return;
        }
        let fallback_ms = state.fallback_ms;
        // Keep both waits outside the lock so painting and shutdown never wait for vblank.
        drop(state);
        let start = Instant::now();
        if output.as_ref().is_some_and(|o| unsafe { o.WaitForVBlank() }.is_err()) {
            output = None;
        }
        if (output.is_none() && unsafe { DwmFlush() } != 0) || start.elapsed() < Duration::from_millis(1) {
            thread::sleep(Duration::from_millis(fallback_ms as u64));
        }
        // Serialize the final check and asynchronous post with deactivation and shutdown.
        state = PACER.lock().unwrap();
        if current(&state) && state.active && TICK_PENDING.try_post() {
            if unsafe { PostMessageW(state.hwnd as HWND, WM_ANIM_TICK, 0, 0) } == 0 {
                ack_tick();
            }
        }
    }
}

pub(crate) fn set_animating(hwnd: HWND, monitor: isize, hz: u32, active: bool) {
    let mut state = PACER.lock().unwrap();
    if !active {
        state.active = false;
        ack_tick();
        return;
    }
    if state.stop {
        return;
    }
    state.hwnd = hwnd as isize;
    state.fallback_ms = frame_interval_ms(hz);
    let generation = state.bind(monitor);
    if let Some(generation) = generation {
        thread::spawn(move || pace(monitor, generation));
    }
    if !state.active || generation.is_some() {
        state.active = true;
        WAKE.notify_all();
    }
}

pub(crate) fn ack_tick() {
    TICK_PENDING.ack();
}

pub(crate) fn shutdown() {
    let mut state = PACER.lock().unwrap();
    state.active = false;
    state.stop = true;
    state.hwnd = 0;
    ack_tick();
    WAKE.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_reused_only_for_an_unchanged_display() {
        let mut state = PacerState::new();
        let first = state.bind(17).unwrap();
        assert_eq!(state.bind(17), None);
        let next = state.bind(23).unwrap();
        assert_ne!(first, next);
        state.monitor = None;
        assert_ne!(state.bind(23), Some(next));
    }

    #[test]
    fn frame_interval_tracks_refresh_without_exceeding_one_15_625_ms_tick() {
        for (hz, ms) in [(60, 15), (0, 15), (30, 15), (120, 8), (144, 7), (165, 6), (240, 4), (u32::MAX, 4)] {
            assert_eq!(frame_interval_ms(hz), ms, "{hz} Hz");
        }
        for hz in 0..=1000 {
            assert!((4..=15).contains(&frame_interval_ms(hz)), "{hz} Hz");
        }
    }

    #[test]
    fn only_one_tick_can_be_pending_until_acknowledged() {
        let gate = TickGate(AtomicBool::new(false));
        assert!(gate.try_post());
        assert!(!gate.try_post());
        gate.ack();
        assert!(gate.try_post());
    }

    #[test]
    fn new_or_resumed_animation_starts_at_the_bounded_display_rate() {
        for (hz, expected) in [(0, 60), (1, 30), (60, 60), (144, 144), (240, 240), (500, 360)] {
            let dt = 1.0 / expected as f32;
            assert_eq!(step_dt(None, hz), dt);
            assert_eq!(step_dt(Some(0.101), hz), dt);
        }
    }

    #[test]
    fn continuous_animation_uses_bounded_elapsed_time_through_100_ms() {
        assert_eq!(step_dt(Some(0.0), 120), 0.001);
        assert_eq!(step_dt(Some(0.012), 120), 0.012);
        assert_eq!(step_dt(Some(0.1), 120), 0.033);
    }
}
