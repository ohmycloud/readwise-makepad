//! Touch selection starts with a whole word; a normal swipe remains scrolling.
use makepad_widgets::makepad_platform::event::finger::{TAP_COUNT_DISTANCE, TAP_COUNT_TIME};
use makepad_widgets::makepad_platform::event::{ScrollEvent, ScrollPhase, TouchState};
use makepad_widgets::{DVec2, Event, MouseButton, Rect};

/// Covers Makepad 2.0 AppKit's 0.25s momentum arming window (`touches_began`)
/// with a small clock/scheduling margin.
const TRACKPAD_MOMENTUM_ARM_WINDOW: f64 = 0.30;
/// Covers Makepad 2.0 AppKit's 0.30s touch-to-tap window (`touches_ended`)
/// with a small scheduling margin.
const TRACKPAD_SYNTHETIC_CLICK_WINDOW: f64 = 0.36;
/// AppKit's `touches_ended` pushes `mouse_down` and `mouse_up` back-to-back in
/// the same callback (microseconds apart). A deliberate physical click has a
/// longer down->up hold duration.
const TRACKPAD_SYNTHETIC_CLICK_MAX_DURATION: f64 = 0.025;
/// Maximum age for treating an unended `Began`/`Changed`/`Momentum` phase as
/// still actively scrolling if the OS drops an end event.
const TRACKPAD_ACTIVE_SCROLL_TIMEOUT: f64 = 0.25;
/// Brief grace window when `MomentumEnded` arrives right before `Touched` as a
/// finger lands to catch kinetic scrolling.
const TRACKPAD_MOMENTUM_STOP_RACE: f64 = 0.08;
/// Brief grace window after `ScrollPhase::Ended` to reject uneven-finger-lift
/// bounce taps at the end of a trackpad swipe.
const TRACKPAD_SCROLL_END_COOLDOWN: f64 = 0.12;

type Position = (usize, usize);

#[derive(Clone, Copy)]
struct TapSample {
    uid: Option<u64>,
    abs: DVec2,
    time: f64,
}

#[derive(Default)]
pub struct DoubleTap {
    pressed: Option<TapSample>,
    previous: Option<TapSample>,
    second_press: bool,
}

#[derive(PartialEq, Eq)]
pub enum TapOutcome {
    None,
    Single,
    Double,
}

impl DoubleTap {
    pub fn cancel(&mut self) {
        self.pressed = None;
        self.previous = None;
        self.second_press = false;
    }

    pub fn second_press(&self) -> bool {
        self.second_press
    }

    /// True when this press would start the second half of a double-tap.
    /// Allows an immediately opened word card to yield cleanly to double-click
    /// word selection without adding a 500 ms wait to every single click.
    pub fn would_begin_second_press(&self, event: &Event, rect: Rect) -> bool {
        let Some(last) = self.previous else {
            return false;
        };
        let sample = match event {
            Event::MouseDown(event) if event.button == MouseButton::PRIMARY => TapSample {
                uid: None,
                abs: event.abs,
                time: event.time,
            },
            Event::TouchUpdate(event) if event.touches.len() == 1 => {
                let touch = &event.touches[0];
                if touch.state != TouchState::Start {
                    return false;
                }
                TapSample {
                    uid: Some(touch.uid),
                    abs: touch.abs,
                    time: event.time,
                }
            }
            _ => return false,
        };
        rect.contains(sample.abs)
            && last.uid.is_some() == sample.uid.is_some()
            && (0.0..TAP_COUNT_TIME).contains(&(sample.time - last.time))
            && (sample.abs - last.abs).length() < TAP_COUNT_DISTANCE
    }

    fn begin(&mut self, sample: TapSample, rect: Rect) {
        if !rect.contains(sample.abs) {
            self.cancel();
            return;
        }
        self.second_press = self.previous.is_some_and(|last| {
            last.uid.is_some() == sample.uid.is_some()
                && (0.0..TAP_COUNT_TIME).contains(&(sample.time - last.time))
                && (sample.abs - last.abs).length() < TAP_COUNT_DISTANCE
        });
        self.pressed = Some(sample);
        if !self.second_press {
            self.previous = None;
        }
    }

    fn move_to(&mut self, uid: Option<u64>, abs: DVec2) {
        if self.pressed.is_some_and(|start| {
            start.uid != uid || (abs - start.abs).length() >= TAP_COUNT_DISTANCE
        }) {
            // Movement cancels permanently, even if the pointer returns.
            self.cancel();
        }
    }

    fn release(&mut self, sample: TapSample, rect: Rect) -> TapOutcome {
        self.move_to(sample.uid, sample.abs);
        let Some(start) = self.pressed.take() else {
            return TapOutcome::None;
        };
        if !rect.contains(sample.abs)
            || !(0.0..TAP_COUNT_TIME).contains(&(sample.time - start.time))
        {
            self.cancel();
            return TapOutcome::None;
        }
        if self.second_press {
            self.cancel();
            TapOutcome::Double
        } else {
            self.previous = Some(start);
            TapOutcome::Single
        }
    }

    pub fn track(&mut self, event: &Event, rect: Rect) -> TapOutcome {
        match event {
            Event::TouchUpdate(event) => {
                if event.touches.len() != 1 {
                    self.cancel();
                    return TapOutcome::None;
                }
                let touch = &event.touches[0];
                let sample = TapSample {
                    uid: Some(touch.uid),
                    abs: touch.abs,
                    time: event.time,
                };
                match touch.state {
                    TouchState::Start => self.begin(sample, rect),
                    TouchState::Move | TouchState::Stable => self.move_to(sample.uid, sample.abs),
                    TouchState::Stop => return self.release(sample, rect),
                    TouchState::Cancel => self.cancel(),
                }
            }
            Event::MouseDown(event) if event.button == MouseButton::PRIMARY => {
                self.begin(
                    TapSample {
                        uid: None,
                        abs: event.abs,
                        time: event.time,
                    },
                    rect,
                );
            }
            Event::MouseMove(event) => self.move_to(None, event.abs),
            Event::MouseUp(event) if event.button == MouseButton::PRIMARY => {
                return self.release(
                    TapSample {
                        uid: None,
                        abs: event.abs,
                        time: event.time,
                    },
                    rect,
                );
            }
            Event::MouseDown(_)
            | Event::LongPress(_)
            | Event::Scroll(_)
            | Event::MouseLeave(_)
            | Event::WindowLostFocus(_)
            | Event::WindowGeomChange(_)
            | Event::LiveEdit
            | Event::ScriptReapply => self.cancel(),
            _ => {}
        }
        TapOutcome::None
    }
}

#[derive(Clone, Copy)]
struct MomentumTouch {
    time: f64,
    stopped_live_scroll: bool,
}

/// Tracks OS trackpad scroll and kinetic-momentum phases so scrollable lists
/// reject inertia-stopping touches and Makepad 2.0 AppKit's synthesized
/// `touches_ended` clicks without blocking deliberate clicks after scrolling.
#[derive(Default)]
pub struct TrackpadScrollGuard {
    scroll_active: bool,
    momentum_active: bool,
    last_scroll_time: Option<f64>,
    last_scroll_end_time: Option<f64>,
    last_momentum_time: Option<f64>,
    momentum_touch: Option<MomentumTouch>,
    primary_down_time: Option<f64>,
}

impl TrackpadScrollGuard {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn is_live_scroll(&self, now: f64) -> bool {
        let active_gesture = self.scroll_active
            && self
                .last_scroll_time
                .is_some_and(|t| (0.0..=TRACKPAD_ACTIVE_SCROLL_TIMEOUT).contains(&(now - t)));
        let active_momentum = self.momentum_active
            && self
                .last_momentum_time
                .is_some_and(|t| (0.0..=TRACKPAD_ACTIVE_SCROLL_TIMEOUT).contains(&(now - t)));
        active_gesture || active_momentum
    }

    fn is_recent_scroll_end(&self, now: f64) -> bool {
        self.last_scroll_end_time
            .is_some_and(|t| (0.0..=TRACKPAD_SCROLL_END_COOLDOWN).contains(&(now - t)))
    }

    fn is_momentum_touch_click(
        &self,
        up_time: f64,
        down_time: Option<f64>,
        block_live_stop: bool,
    ) -> bool {
        let Some(touch) = self.momentum_touch else {
            return false;
        };
        if !(0.0..=TRACKPAD_SYNTHETIC_CLICK_WINDOW).contains(&(up_time - touch.time)) {
            return false;
        }
        if block_live_stop && touch.stopped_live_scroll {
            return true;
        }
        down_time.is_some_and(|down| {
            (0.0..TRACKPAD_SYNTHETIC_CLICK_MAX_DURATION).contains(&(up_time - down))
        })
    }

    pub fn observe_scroll(&mut self, scroll: &ScrollEvent) {
        match scroll.phase {
            ScrollPhase::Began | ScrollPhase::Changed => {
                self.scroll_active = true;
                self.momentum_active = false;
                self.last_scroll_time = Some(scroll.time);
                // AppKit disqualifies its synthetic tap on Began/Changed/Ended.
                self.momentum_touch = None;
            }
            ScrollPhase::Ended => {
                self.scroll_active = false;
                self.last_scroll_time = Some(scroll.time);
                self.last_scroll_end_time = Some(scroll.time);
                self.momentum_touch = None;
            }
            ScrollPhase::Momentum => {
                self.scroll_active = false;
                self.momentum_active = true;
                self.last_momentum_time = Some(scroll.time);
                self.momentum_touch = None;
            }
            ScrollPhase::MomentumEnded => {
                self.momentum_active = false;
                // Keep `last_momentum_time` and `momentum_touch`: AppKit does
                // not clear `last_momentum` on `MomentumEnded`, so lifting a
                // finger within 0.25s can still synthesize a click.
            }
            ScrollPhase::Touched => {
                let live_momentum = self.momentum_active
                    && self.last_momentum_time.is_some_and(|t| {
                        (0.0..=TRACKPAD_ACTIVE_SCROLL_TIMEOUT).contains(&(scroll.time - t))
                    });
                let recent_momentum = self.last_momentum_time.is_some_and(|t| {
                    (0.0..=TRACKPAD_MOMENTUM_ARM_WINDOW).contains(&(scroll.time - t))
                });
                let stopped_race = self.last_momentum_time.is_some_and(|t| {
                    (0.0..=TRACKPAD_MOMENTUM_STOP_RACE).contains(&(scroll.time - t))
                });
                let live_scroll = self.scroll_active
                    && self.last_scroll_time.is_some_and(|t| {
                        (0.0..=TRACKPAD_ACTIVE_SCROLL_TIMEOUT).contains(&(scroll.time - t))
                    });
                let recent_scroll_end = self.is_recent_scroll_end(scroll.time);
                if live_momentum || recent_momentum || live_scroll || recent_scroll_end {
                    self.momentum_touch = Some(MomentumTouch {
                        time: scroll.time,
                        stopped_live_scroll: live_momentum
                            || stopped_race
                            || live_scroll
                            || recent_scroll_end,
                    });
                } else {
                    self.momentum_touch = None;
                }
                self.momentum_active = false;
                self.scroll_active = false;
            }
            ScrollPhase::None => {}
        }
    }

    pub fn observe_mouse_move(&mut self, time: f64) {
        if let Some(touch) = self.momentum_touch {
            if !(0.0..=TRACKPAD_SYNTHETIC_CLICK_WINDOW).contains(&(time - touch.time)) {
                self.momentum_touch = None;
            }
        }
    }

    fn allow_list_mouse_down(&mut self, time: f64, primary: bool) -> bool {
        self.primary_down_time = primary.then_some(time);
        if !primary {
            return false;
        }
        let blocked_by_live_stop = self.momentum_touch.is_some_and(|touch| {
            touch.stopped_live_scroll
                && (0.0..=TRACKPAD_SYNTHETIC_CLICK_WINDOW).contains(&(time - touch.time))
        });
        !(self.is_live_scroll(time) || self.is_recent_scroll_end(time) || blocked_by_live_stop)
    }

    fn suppress_list_mouse_up(&mut self, time: f64, primary: bool) -> bool {
        let down_time = if primary {
            self.primary_down_time.take()
        } else {
            None
        };
        let suppressed = self.is_live_scroll(time)
            || self.is_recent_scroll_end(time)
            || self.is_momentum_touch_click(time, down_time, true);
        if primary {
            self.momentum_touch = None;
        }
        suppressed
    }

    /// Returns `true` on an `Event::MouseUp(PRIMARY)` synthesized back-to-back
    /// by Makepad 2.0's AppKit `touches_ended` handler after trackpad momentum.
    pub fn observe_event_for_phantom_click(&mut self, event: &Event) -> bool {
        match event {
            Event::Scroll(scroll) => {
                self.observe_scroll(scroll);
                false
            }
            Event::MouseMove(event) => {
                self.observe_mouse_move(event.time);
                false
            }
            Event::MouseDown(event) => {
                self.primary_down_time =
                    (event.button == MouseButton::PRIMARY).then_some(event.time);
                false
            }
            Event::MouseUp(event) => {
                if event.button != MouseButton::PRIMARY {
                    return false;
                }
                let down_time = self.primary_down_time.take();
                let phantom = self.is_momentum_touch_click(event.time, down_time, false);
                self.momentum_touch = None;
                phantom
            }
            Event::WindowLostFocus(_) | Event::LiveEdit | Event::ScriptReapply => {
                self.reset();
                false
            }
            _ => false,
        }
    }
}

/// A scrolling list must remember movement even if the pointer returns to its origin.
#[derive(Default)]
pub struct ListTap {
    origin: Option<(u64, DVec2)>,
    trackpad: TrackpadScrollGuard,
}

impl ListTap {
    pub fn cancel(&mut self) {
        self.origin = None;
    }

    fn move_to(&mut self, uid: u64, abs: DVec2) {
        if self.origin.is_some_and(|(origin_uid, origin)| {
            uid != origin_uid || (abs - origin).length() >= TAP_COUNT_DISTANCE
        }) {
            self.cancel();
        }
    }

    fn release(&mut self, uid: u64, abs: DVec2, rect: Rect) -> bool {
        self.move_to(uid, abs);
        self.origin.take().is_some() && rect.contains(abs)
    }

    /// Gate child click actions while still forwarding every release to clear capture.
    pub fn allows_click(&mut self, event: &Event, rect: Rect) -> bool {
        match event {
            Event::TouchUpdate(event) => {
                if event.touches.len() != 1 {
                    self.cancel();
                    return false;
                }
                let touch = &event.touches[0];
                match touch.state {
                    TouchState::Start => {
                        self.origin = rect.contains(touch.abs).then_some((touch.uid, touch.abs));
                    }
                    TouchState::Move | TouchState::Stable => self.move_to(touch.uid, touch.abs),
                    TouchState::Stop => return self.release(touch.uid, touch.abs, rect),
                    TouchState::Cancel => self.cancel(),
                }
                false
            }
            Event::MouseDown(event) => {
                let primary = event.button == MouseButton::PRIMARY;
                let allowed = self.trackpad.allow_list_mouse_down(event.time, primary);
                self.origin = (allowed && rect.contains(event.abs)).then_some((0, event.abs));
                false
            }
            Event::MouseMove(event) => {
                self.trackpad.observe_mouse_move(event.time);
                self.move_to(0, event.abs);
                false
            }
            Event::MouseUp(event) => {
                let primary = event.button == MouseButton::PRIMARY;
                if self.trackpad.suppress_list_mouse_up(event.time, primary) {
                    self.cancel();
                    return false;
                }
                self.release(0, event.abs, rect) && primary
            }
            Event::Scroll(scroll) => {
                self.cancel();
                self.trackpad.observe_scroll(scroll);
                false
            }
            Event::LongPress(_) | Event::MouseLeave(_) => {
                self.cancel();
                false
            }
            Event::WindowLostFocus(_) | Event::LiveEdit | Event::ScriptReapply => {
                self.cancel();
                self.trackpad.reset();
                false
            }
            _ => true,
        }
    }
}

/// A toolbar tap must never be inferred from a swipe that returns to its origin.
#[derive(Default)]
pub struct ToolbarTap {
    origin: Option<(u64, DVec2, f64)>,
}

impl ToolbarTap {
    pub fn begin(&mut self, uid: u64, abs: DVec2, time: f64) {
        self.origin = Some((uid, abs, time));
    }

    pub fn cancel(&mut self) {
        self.origin = None;
    }

    pub fn move_to(&mut self, uid: u64, abs: DVec2) {
        if self.origin.is_some_and(|(origin_uid, origin, _)| {
            uid != origin_uid || (abs - origin).length() > 10.0
        }) {
            self.cancel();
        }
    }

    pub fn end(&mut self, uid: u64, abs: DVec2, time: f64) -> bool {
        self.origin
            .take()
            .is_some_and(|(origin_uid, origin, started)| {
                uid == origin_uid
                    && (abs - origin).length() <= 10.0
                    && (0.0..=0.4).contains(&(time - started))
            })
    }
}

#[derive(Debug)]
pub struct TouchSelection {
    pub uid: u64,
    origin: DVec2,
    word: (Position, Position),
    dragging: bool,
}

impl TouchSelection {
    pub fn new(uid: u64, origin: DVec2, word: (Position, Position)) -> Self {
        Self {
            uid,
            origin,
            word,
            dragging: false,
        }
    }

    pub fn range_at(&mut self, abs: DVec2, hit: Position) -> (Position, Position) {
        self.dragging |= (abs - self.origin).length() > 8.0;
        if !self.dragging || (self.word.0..=self.word.1).contains(&hit) {
            return self.word;
        }
        if hit < self.word.0 {
            (hit, self.word.1)
        } else {
            (self.word.0, hit)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use makepad_widgets::dvec2;

    fn list_touch(uid: u64, state: TouchState, abs: DVec2) -> Event {
        use makepad_widgets::makepad_platform::event::{TouchPoint, TouchUpdateEvent};
        use makepad_widgets::WindowId;
        Event::TouchUpdate(TouchUpdateEvent {
            time: 1.0,
            window_id: WindowId(0, 0),
            modifiers: Default::default(),
            touches: vec![TouchPoint {
                state,
                abs,
                time: 1.0,
                uid,
                rotation_angle: 0.0,
                force: 1.0,
                radius: dvec2(1.0, 1.0),
                handled: Default::default(),
                sweep_lock: Default::default(),
            }],
        })
    }

    fn list_rect() -> Rect {
        Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(300.0, 600.0),
        }
    }

    fn tap_at(time: f64, state: TouchState, abs: DVec2) -> Event {
        let mut event = list_touch((time * 10.0) as u64, state, abs);
        if let Event::TouchUpdate(e) = &mut event {
            e.time = time;
            e.touches[0].uid = if time < 1.2 { 1 } else { 2 };
        }
        event
    }

    #[test]
    fn double_tap_requires_two_completed_nearby_taps() {
        let mut tap = DoubleTap::default();
        let p = dvec2(100.0, 200.0);
        assert!(matches!(
            tap.track(&tap_at(1.0, TouchState::Start, p), list_rect()),
            TapOutcome::None
        ));
        assert!(matches!(
            tap.track(&tap_at(1.1, TouchState::Stop, p), list_rect()),
            TapOutcome::Single
        ));
        tap.track(&tap_at(1.2, TouchState::Start, p), list_rect());
        assert!(tap.second_press());
        assert!(matches!(
            tap.track(&tap_at(1.3, TouchState::Stop, p), list_rect()),
            TapOutcome::Double
        ));
        assert!(matches!(
            tap.track(&tap_at(1.3, TouchState::Stop, p), list_rect()),
            TapOutcome::None
        ));
    }

    #[test]
    fn double_tap_rejects_swipes_backtracking_long_press_and_distant_taps() {
        let p = dvec2(100.0, 200.0);
        for (move_to, release, time) in [
            (dvec2(120.0, 200.0), p, 1.3),
            (p, p, 1.8),
            (p, dvec2(130.0, 200.0), 1.3),
        ] {
            let mut tap = DoubleTap::default();
            tap.track(&tap_at(1.0, TouchState::Start, p), list_rect());
            tap.track(&tap_at(1.1, TouchState::Stop, p), list_rect());
            tap.track(&tap_at(1.2, TouchState::Start, p), list_rect());
            tap.track(&tap_at(1.21, TouchState::Move, move_to), list_rect());
            assert!(matches!(
                tap.track(&tap_at(time, TouchState::Stop, release), list_rect()),
                TapOutcome::None
            ));
        }
        let mut tap = DoubleTap::default();
        tap.track(&tap_at(1.0, TouchState::Start, p), list_rect());
        tap.track(&tap_at(1.1, TouchState::Stop, p), list_rect());
        tap.track(&tap_at(1.7, TouchState::Start, p), list_rect());
        assert!(!tap.second_press());
    }

    #[test]
    fn would_begin_second_press_matches_only_nearby_timely_same_family_press() {
        use makepad_widgets::makepad_platform::event::{MouseDownEvent, MouseUpEvent};
        use makepad_widgets::{Area, WindowId};
        let p = dvec2(100.0, 200.0);
        let mouse_down = |time, abs, button| {
            Event::MouseDown(MouseDownEvent {
                abs,
                time,
                button,
                window_id: WindowId(0, 0),
                modifiers: Default::default(),
                handled: std::cell::Cell::new(Area::Empty),
            })
        };
        let mouse_up = |time, abs| {
            Event::MouseUp(MouseUpEvent {
                abs,
                time,
                button: MouseButton::PRIMARY,
                window_id: WindowId(0, 0),
                modifiers: Default::default(),
            })
        };
        let mut tap = DoubleTap::default();
        assert!(!tap.would_begin_second_press(&mouse_down(1.0, p, MouseButton::PRIMARY), list_rect()));
        tap.track(&mouse_down(1.0, p, MouseButton::PRIMARY), list_rect());
        assert!(matches!(
            tap.track(&mouse_up(1.08, p), list_rect()),
            TapOutcome::Single
        ));
        assert!(tap.would_begin_second_press(
            &mouse_down(1.2, p + dvec2(2.0, 1.0), MouseButton::PRIMARY),
            list_rect()
        ));
        // Secondary button, distant click, expired window, or touch family must not match.
        assert!(!tap.would_begin_second_press(
            &mouse_down(1.2, p, MouseButton::SECONDARY),
            list_rect()
        ));
        assert!(!tap.would_begin_second_press(
            &mouse_down(1.2, p + dvec2(40.0, 0.0), MouseButton::PRIMARY),
            list_rect()
        ));
        assert!(!tap.would_begin_second_press(
            &mouse_down(1.7, p, MouseButton::PRIMARY),
            list_rect()
        ));
        assert!(!tap.would_begin_second_press(&tap_at(1.2, TouchState::Start, p), list_rect()));
    }

    #[test]
    fn pointer_double_click_and_cancelled_inertia_do_not_share_old_taps() {
        use makepad_widgets::makepad_platform::event::{MouseDownEvent, MouseUpEvent};
        use makepad_widgets::{Area, WindowId};
        let p = dvec2(100.0, 200.0);
        let mut tap = DoubleTap::default();
        for (time, expected) in [(1.0, TapOutcome::Single), (1.2, TapOutcome::Double)] {
            let down = Event::MouseDown(MouseDownEvent {
                abs: p,
                time,
                button: MouseButton::PRIMARY,
                window_id: WindowId(0, 0),
                modifiers: Default::default(),
                handled: std::cell::Cell::new(Area::Empty),
            });
            let up = Event::MouseUp(MouseUpEvent {
                abs: p,
                time: time + 0.08,
                button: MouseButton::PRIMARY,
                window_id: WindowId(0, 0),
                modifiers: Default::default(),
            });
            tap.track(&down, list_rect());
            assert!(tap.track(&up, list_rect()) == expected);
        }
        tap.track(&tap_at(1.0, TouchState::Start, p), list_rect());
        tap.cancel(); // PortalList reports that this press stopped a flick.
        assert!(tap.track(&tap_at(1.1, TouchState::Stop, p), list_rect()) == TapOutcome::None);
        tap.track(&tap_at(1.2, TouchState::Start, p), list_rect());
        assert!(tap.track(&tap_at(1.3, TouchState::Stop, p), list_rect()) == TapOutcome::Single);
    }

    #[test]
    fn double_tap_is_cancelled_by_multitouch_scroll_and_reload() {
        let p = dvec2(100.0, 200.0);
        let mut multi = list_touch(2, TouchState::Move, p);
        if let Event::TouchUpdate(e) = &mut multi {
            let mut other = e.touches[0].clone();
            other.uid = 3;
            e.touches.push(other);
        }
        let scroll = Event::Scroll(makepad_widgets::makepad_platform::event::ScrollEvent {
            abs: p,
            scroll: dvec2(0.0, 20.0),
            window_id: makepad_widgets::WindowId(0, 0),
            modifiers: Default::default(),
            handled_x: Default::default(),
            handled_y: Default::default(),
            is_mouse: true,
            time: 1.25,
            phase: makepad_widgets::makepad_platform::event::ScrollPhase::None,
        });
        for cancel in [
            multi,
            scroll,
            list_touch(3, TouchState::Move, p),
            Event::LiveEdit,
            Event::ScriptReapply,
        ] {
            let mut tap = DoubleTap::default();
            tap.track(&tap_at(1.0, TouchState::Start, p), list_rect());
            tap.track(&tap_at(1.1, TouchState::Stop, p), list_rect());
            tap.track(&tap_at(1.2, TouchState::Start, p), list_rect());
            tap.track(&cancel, list_rect());
            assert!(matches!(
                tap.track(&tap_at(1.3, TouchState::Stop, p), list_rect()),
                TapOutcome::None
            ));
        }
    }

    #[test]
    fn list_scroll_and_backtracking_never_activate_the_released_row() {
        for end in [dvec2(100.0, 170.0), dvec2(100.0, 200.0)] {
            let mut tap = ListTap::default();
            tap.allows_click(
                &list_touch(1, TouchState::Start, dvec2(100.0, 200.0)),
                list_rect(),
            );
            tap.allows_click(
                &list_touch(1, TouchState::Move, dvec2(100.0, 170.0)),
                list_rect(),
            );
            assert!(!tap.allows_click(&list_touch(1, TouchState::Stop, end), list_rect()));
        }
    }

    #[test]
    fn list_tap_tolerates_jitter_and_recovers_after_cancelled_scroll() {
        let mut tap = ListTap::default();
        tap.allows_click(
            &list_touch(1, TouchState::Start, dvec2(100.0, 200.0)),
            list_rect(),
        );
        tap.allows_click(
            &list_touch(1, TouchState::Move, dvec2(100.0, 195.0)),
            list_rect(),
        );
        assert!(!tap.allows_click(
            &list_touch(1, TouchState::Stop, dvec2(100.0, 200.0)),
            list_rect()
        ));
        tap.allows_click(
            &list_touch(2, TouchState::Start, dvec2(100.0, 200.0)),
            list_rect(),
        );
        tap.allows_click(
            &list_touch(2, TouchState::Move, dvec2(102.0, 201.0)),
            list_rect(),
        );
        assert!(tap.allows_click(
            &list_touch(2, TouchState::Stop, dvec2(103.0, 201.0)),
            list_rect()
        ));
        assert!(!tap.allows_click(
            &list_touch(2, TouchState::Stop, dvec2(103.0, 201.0)),
            list_rect()
        ));
    }

    #[test]
    fn list_touch_that_stops_a_flick_does_not_activate_a_chapter() {
        let mut tap = ListTap::default();
        let start = list_touch(1, TouchState::Start, dvec2(100.0, 200.0));
        let stop = list_touch(1, TouchState::Stop, dvec2(100.0, 200.0));
        tap.allows_click(&start, list_rect());
        // PortalList reports was_scrolling on the down event that stops a flick.
        tap.cancel();
        assert!(!tap.allows_click(&stop, list_rect()));
        tap.allows_click(&start, list_rect());
        assert!(tap.allows_click(&stop, list_rect()));
    }

    #[test]
    fn list_multi_touch_and_layout_reload_cancel_pending_activation() {
        let mut tap = ListTap::default();
        let start = list_touch(1, TouchState::Start, dvec2(100.0, 200.0));
        let stop = list_touch(1, TouchState::Stop, dvec2(100.0, 200.0));
        tap.allows_click(&start, list_rect());
        let mut multi = list_touch(2, TouchState::Start, dvec2(150.0, 200.0));
        if let (Event::TouchUpdate(multi), Event::TouchUpdate(start)) = (&mut multi, &start) {
            multi.touches.push(start.touches[0].clone());
        }
        assert!(!tap.allows_click(&multi, list_rect()));
        assert!(!tap.allows_click(&stop, list_rect()));
        tap.allows_click(&start, list_rect());
        tap.allows_click(&Event::LiveEdit, list_rect());
        assert!(!tap.allows_click(&stop, list_rect()));
    }

    fn mouse_down_at(time: f64, abs: DVec2) -> Event {
        use makepad_widgets::makepad_platform::event::MouseDownEvent;
        use makepad_widgets::{Area, WindowId};
        Event::MouseDown(MouseDownEvent {
            abs,
            time,
            button: MouseButton::PRIMARY,
            window_id: WindowId(0, 0),
            modifiers: Default::default(),
            handled: std::cell::Cell::new(Area::Empty),
        })
    }

    fn mouse_move_at(time: f64, abs: DVec2) -> Event {
        use makepad_widgets::makepad_platform::event::MouseMoveEvent;
        use makepad_widgets::{Area, WindowId};
        Event::MouseMove(MouseMoveEvent {
            abs,
            lock_delta: dvec2(0.0, 0.0),
            time,
            window_id: WindowId(0, 0),
            modifiers: Default::default(),
            handled: std::cell::Cell::new(Area::Empty),
        })
    }

    fn mouse_up_at(time: f64, abs: DVec2) -> Event {
        use makepad_widgets::makepad_platform::event::MouseUpEvent;
        use makepad_widgets::WindowId;
        Event::MouseUp(MouseUpEvent {
            abs,
            time,
            button: MouseButton::PRIMARY,
            window_id: WindowId(0, 0),
            modifiers: Default::default(),
        })
    }

    fn scroll_event(time: f64, phase: ScrollPhase, scroll: DVec2, is_mouse: bool) -> Event {
        Event::Scroll(ScrollEvent {
            abs: dvec2(100.0, 200.0),
            scroll,
            window_id: makepad_widgets::WindowId(0, 0),
            modifiers: Default::default(),
            handled_x: Default::default(),
            handled_y: Default::default(),
            is_mouse,
            time,
            phase,
        })
    }

    #[test]
    fn list_trackpad_momentum_stop_and_phantom_click_never_activate() {
        let p = dvec2(100.0, 200.0);

        // 1. Makepad 2.0 AppKit `touches_ended` phantom click after touching
        // trackpad to stop kinetic scrolling.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(1.00, ScrollPhase::Began, dvec2(0.0, -10.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.02, ScrollPhase::Changed, dvec2(0.0, -30.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.05, ScrollPhase::Ended, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.07, ScrollPhase::Momentum, dvec2(0.0, -20.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.12, ScrollPhase::Touched, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.122, ScrollPhase::MomentumEnded, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(1.2500, p), list_rect());
        assert!(!tap.allows_click(&mouse_up_at(1.2501, p), list_rect()));

        // 2. MomentumEnded arrives right before Touched (stop race), followed
        // by a physical click stopping inertia.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(2.00, ScrollPhase::Momentum, dvec2(0.0, -18.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(2.01, ScrollPhase::MomentumEnded, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(2.015, ScrollPhase::Touched, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(2.03, p), list_rect());
        assert!(!tap.allows_click(&mouse_up_at(2.11, p), list_rect()));

        // 3. Moving the cursor with one finger within AppKit's 0.25s post-momentum
        // window and lifting triggers a back-to-back synthetic click; must reject.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(3.00, ScrollPhase::Momentum, dvec2(0.0, -12.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(3.02, ScrollPhase::MomentumEnded, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(3.18, ScrollPhase::Touched, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_move_at(3.22, dvec2(140.0, 260.0)), list_rect());
        tap.allows_click(&mouse_down_at(3.3200, dvec2(140.0, 260.0)), list_rect());
        assert!(!tap.allows_click(&mouse_up_at(3.3201, dvec2(140.0, 260.0)), list_rect()));

        // 4. Direct physical click while momentum is still active (inertia stop).
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(4.00, ScrollPhase::Momentum, dvec2(0.0, -15.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(4.02, p), list_rect());
        assert!(!tap.allows_click(&mouse_up_at(4.10, p), list_rect()));

        // 5. Uneven-finger-lift bounce right after ScrollPhase::Ended.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(5.00, ScrollPhase::Changed, dvec2(0.0, -15.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(5.02, ScrollPhase::Ended, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(5.06, p), list_rect());
        assert!(!tap.allows_click(&mouse_up_at(5.061, p), list_rect()));
    }

    #[test]
    fn list_allows_deliberate_clicks_after_scroll_stops_and_after_mouse_wheel() {
        let p = dvec2(100.0, 200.0);

        // 1. Deliberate physical click after momentum has already ended.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(1.00, ScrollPhase::Momentum, dvec2(0.0, -12.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.02, ScrollPhase::MomentumEnded, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(1.18, ScrollPhase::Touched, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(1.20, p), list_rect());
        assert!(tap.allows_click(&mouse_up_at(1.28, p), list_rect()));

        // 2. macOS tap-to-click once outside the 0.30s post-momentum arming window.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(2.00, ScrollPhase::Momentum, dvec2(0.0, -12.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(2.02, ScrollPhase::MomentumEnded, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(
            &scroll_event(2.35, ScrollPhase::Touched, dvec2(0.0, 0.0), false),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(2.4000, p), list_rect());
        assert!(tap.allows_click(&mouse_up_at(2.4005, p), list_rect()));

        // 3. Discrete mouse wheel scroll followed immediately by a click.
        let mut tap = ListTap::default();
        tap.allows_click(
            &scroll_event(3.00, ScrollPhase::None, dvec2(0.0, -32.0), true),
            list_rect(),
        );
        tap.allows_click(&mouse_down_at(3.05, p), list_rect());
        assert!(tap.allows_click(&mouse_up_at(3.12, p), list_rect()));
    }

    #[test]
    fn app_trackpad_guard_suppresses_only_appkit_phantom_clicks() {
        let p = dvec2(40.0, 80.0);
        let mut guard = TrackpadScrollGuard::default();

        // Phantom click synthesized after scrolling and moving pointer to sidebar.
        assert!(!guard.observe_event_for_phantom_click(&scroll_event(
            1.00,
            ScrollPhase::Momentum,
            dvec2(0.0, -20.0),
            false
        )));
        assert!(!guard.observe_event_for_phantom_click(&scroll_event(
            1.15,
            ScrollPhase::Touched,
            dvec2(0.0, 0.0),
            false
        )));
        assert!(!guard.observe_event_for_phantom_click(&mouse_move_at(1.20, p)));
        assert!(!guard.observe_event_for_phantom_click(&mouse_down_at(1.2800, p)));
        assert!(guard.observe_event_for_phantom_click(&mouse_up_at(1.2801, p)));

        // Deliberate physical click on a sidebar button right after scrolling.
        assert!(!guard.observe_event_for_phantom_click(&scroll_event(
            2.00,
            ScrollPhase::Momentum,
            dvec2(0.0, -20.0),
            false
        )));
        assert!(!guard.observe_event_for_phantom_click(&scroll_event(
            2.12,
            ScrollPhase::Touched,
            dvec2(0.0, 0.0),
            false
        )));
        assert!(!guard.observe_event_for_phantom_click(&mouse_down_at(2.14, p)));
        assert!(!guard.observe_event_for_phantom_click(&mouse_up_at(2.22, p)));

        // Normal tap-to-click with no recent trackpad momentum.
        assert!(!guard.observe_event_for_phantom_click(&scroll_event(
            5.00,
            ScrollPhase::Touched,
            dvec2(0.0, 0.0),
            false
        )));
        assert!(!guard.observe_event_for_phantom_click(&mouse_down_at(5.0500, p)));
        assert!(!guard.observe_event_for_phantom_click(&mouse_up_at(5.0502, p)));
    }

    #[test]
    fn ordinary_tap_tolerates_jitter_but_does_not_accept_long_press() {
        let mut tap = ToolbarTap::default();
        tap.begin(1, dvec2(100.0, 200.0), 1.0);
        tap.move_to(1, dvec2(102.0, 201.0));
        assert!(tap.end(1, dvec2(103.0, 201.0), 1.2));
        assert!(!tap.end(1, dvec2(103.0, 201.0), 1.3));
        tap.begin(1, dvec2(100.0, 200.0), 2.0);
        assert!(!tap.end(1, dvec2(100.0, 200.0), 2.5));
    }

    #[test]
    fn swipe_backtracking_other_fingers_and_cancel_are_not_toolbar_taps() {
        let mut tap = ToolbarTap::default();
        tap.begin(1, dvec2(100.0, 200.0), 1.0);
        tap.move_to(1, dvec2(130.0, 200.0));
        assert!(!tap.end(1, dvec2(100.0, 200.0), 1.2));
        tap.begin(1, dvec2(100.0, 200.0), 1.0);
        assert!(!tap.end(2, dvec2(100.0, 200.0), 1.2));
        tap.begin(1, dvec2(100.0, 200.0), 1.0);
        tap.cancel();
        assert!(!tap.end(1, dvec2(100.0, 200.0), 1.2));
    }

    #[test]
    fn release_and_finger_jitter_keep_the_whole_word() {
        let word = ((3, 10), (3, 19));
        let mut selection = TouchSelection::new(7, dvec2(100.0, 200.0), word);
        assert_eq!(selection.range_at(dvec2(100.0, 200.0), (3, 10)), word);
        assert_eq!(selection.range_at(dvec2(102.0, 201.0), (3, 13)), word);
        assert_eq!(selection.range_at(dvec2(102.0, 201.0), (3, 20)), word);
    }

    #[test]
    fn drag_extends_in_both_directions_and_across_paragraphs() {
        let mut selection = TouchSelection::new(7, dvec2(100.0, 200.0), ((3, 10), (3, 19)));
        assert_eq!(
            selection.range_at(dvec2(140.0, 200.0), (3, 25)),
            ((3, 10), (3, 25))
        );
        assert_eq!(
            selection.range_at(dvec2(60.0, 200.0), (3, 5)),
            ((3, 5), (3, 19))
        );
        assert_eq!(
            selection.range_at(dvec2(100.0, 250.0), (4, 6)),
            ((3, 10), (4, 6))
        );
        assert_eq!(
            selection.range_at(dvec2(100.0, 150.0), (2, 8)),
            ((2, 8), (3, 19))
        );
        assert_eq!(
            selection.range_at(dvec2(100.0, 200.0), (3, 15)),
            ((3, 10), (3, 19))
        );
    }
}
