use super::handles::How;
use super::hover::Over;
use super::{Board, Drag, Tool};
use crate::pointer::{Finger, Phase, Sample};
use gpui::{Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, Task, Window, px};
use std::time::{Duration, Instant};

const STILL: f32 = 9.;

#[derive(Default)]
pub struct Touch {
    down: Vec<(u32, Point<Pixels>)>,
    start: Point<Pixels>,
    act: Act,
    speed: Point<f32>,
    heard: Option<Instant>,
    tapped: Option<(Instant, Point<Pixels>)>,
    wait: Option<Task<()>>,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Act {
    #[default]
    Tap,
    Pan,
    Pinch,
    Draw,
    Change,
    Guide,
    Done,
}

fn far(one: Point<Pixels>, two: Point<Pixels>) -> f32 {
    let by = one - two;
    by.x.as_f32().hypot(by.y.as_f32())
}

fn click(at: Point<Pixels>, button: MouseButton, count: usize, window: &mut Window, cx: &mut Context<Board>) {
    let modifiers = Modifiers::default();
    window.defer(cx, move |window, cx| {
        for input in [
            PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers }),
            PlatformInput::MouseDown(MouseDownEvent { button, position: at, modifiers, click_count: count, first_mouse: false }),
            PlatformInput::MouseUp(MouseUpEvent { button, position: at, modifiers, click_count: count }),
        ] {
            window.dispatch_event(input, cx);
        }
    });
}

impl Board {
    pub fn finger(&mut self, finger: Finger, window: &mut Window, cx: &mut Context<Self>) {
        if self.show.is_some() {
            return self.finger_show(finger, window, cx);
        }
        if finger.phase == Phase::Down {
            cx.emit(super::Said::Here);
        }
        match finger.phase {
            Phase::Down => self.finger_down(finger, window, cx),
            Phase::Move => self.finger_moved(finger, cx),
            Phase::Up => self.finger_up(finger, window, cx),
        }
        cx.notify();
    }

    fn finger_show(&mut self, finger: Finger, window: &mut Window, cx: &mut Context<Self>) {
        match finger.phase {
            Phase::Down => (self.touch.start, self.touch.down) = (finger.at, Vec::new()),
            Phase::Move => {}
            Phase::Up => {
                let by = finger.at - self.touch.start;
                if by.x.abs() > px(50.) && by.x.abs() > by.y.abs() {
                    self.turn(by.x < px(0.), cx);
                } else if far(self.touch.start, finger.at) <= STILL {
                    click(finger.at, MouseButton::Left, 1, window, cx);
                } else {
                    self.show_wheel(by.y.as_f32(), cx);
                }
            }
        }
        self.stir(cx);
    }

    fn pair(&self) -> Option<(Point<Pixels>, f32)> {
        let [(_, one), (_, two), ..] = self.touch.down[..] else { return None };
        Some(((one + two) / 2., far(one, two).max(10.)))
    }

    fn finger_down(&mut self, finger: Finger, window: &mut Window, cx: &mut Context<Self>) {
        self.touch.wait = None;
        self.touch.down.push((finger.id, finger.at));
        if self.touch.down.len() > 1 {
            if self.touch.act == Act::Guide {
                return self.drag = None;
            }
            if self.touch.act == Act::Draw {
                self.drag = None;
            }
            self.touch.act = Act::Pinch;
            return;
        }
        (self.touch.start, self.touch.act, self.touch.speed) = (finger.at, Act::Tap, Point::default());
        self.touch.heard = Some(Instant::now());
        if self.press_guide(finger.at, cx) {
            return self.touch.act = Act::Guide;
        }
        let draws = self.book.read(cx).saved.finger;
        if draws && !matches!(self.tool, Tool::Point | Tool::Hand) {
            self.touch.act = Act::Draw;
            return self.pen(sample(finger), cx);
        }
        if let Some(how) = self.grab(finger.at) {
            self.touch.act = Act::Change;
            return self.begin_change(how, self.spot(finger.at), cx);
        }
        self.touch.wait = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(550)).await;
            let _ = this.update_in(cx, |board, window, cx| {
                if board.touch.act == Act::Tap && board.touch.down.len() == 1 {
                    board.touch.act = Act::Done;
                    click(board.touch.start, MouseButton::Right, 1, window, cx);
                }
            });
        }));
    }

    fn grab(&self, at: Point<Pixels>) -> Option<How> {
        match self.over_at(at, false) {
            _ if self.picked.is_empty() => None,
            Over::Corner(corner) => Some(How::Scale(corner)),
            Over::Turn => Some(How::Turn),
            Over::Picked => Some(How::Move),
            _ => None,
        }
    }

    fn finger_moved(&mut self, finger: Finger, cx: &mut Context<Self>) {
        let (before, was) = (self.pair(), self.touch.down.clone());
        let Some(place) = self.touch.down.iter().position(|(id, _)| *id == finger.id) else { return };
        let old = std::mem::replace(&mut self.touch.down[place].1, finger.at);
        match self.touch.act {
            Act::Pinch => {
                let (Some((from, apart)), Some((to, now))) = (before, self.pair()) else { return };
                self.scroll(to - from, cx);
                self.zoom_to(self.view.zoom * now / apart, to, cx);
            }
            Act::Guide => match (&was[..], &self.touch.down[..]) {
                ([one, two, ..], [first, second, ..]) => self.twist_guide([one.1, two.1], [first.1, second.1], cx),
                _ => self.slide_guide(self.spot(finger.at), cx),
            },
            Act::Draw => self.pen(sample(finger), cx),
            Act::Change => self.change_to(self.spot(finger.at), false, cx),
            Act::Tap if far(self.touch.start, finger.at) > STILL => {
                (self.touch.act, self.touch.wait) = (Act::Pan, None);
                self.touch.heard = Some(Instant::now());
            }
            Act::Pan => {
                let by = finger.at - old;
                let past = self.touch.heard.replace(Instant::now()).map_or(8., |heard| heard.elapsed().as_secs_f32() * 1000.).max(1.);
                let speed = by.map(|by| by.as_f32() / past);
                self.touch.speed = self.touch.speed * 0.6 + speed * 0.4;
                self.scroll(by, cx);
            }
            Act::Tap | Act::Done => {}
        }
    }

    fn finger_up(&mut self, finger: Finger, window: &mut Window, cx: &mut Context<Self>) {
        self.touch.down.retain(|(id, _)| *id != finger.id);
        if !self.touch.down.is_empty() {
            return;
        }
        self.touch.wait = None;
        match std::mem::replace(&mut self.touch.act, Act::Done) {
            Act::Tap => {
                let twice = self.touch.tapped.is_some_and(|(when, at)| when.elapsed() < Duration::from_millis(400) && far(at, finger.at) < 24.);
                self.touch.tapped = (!twice).then(|| (Instant::now(), finger.at));
                click(self.touch.start, MouseButton::Left, 1 + twice as usize, window, cx);
            }
            Act::Draw | Act::Change | Act::Guide if self.drag.is_some() => self.release(self.inside(self.spot(finger.at)), cx),
            Act::Pan if self.touch.heard.is_some_and(|heard| heard.elapsed() < Duration::from_millis(60)) => self.glide(cx),
            _ => {}
        }
        if self.drag.as_ref().is_some_and(|drag| matches!(drag, Drag::Pan { .. })) {
            self.drag = None;
        }
    }

    fn glide(&mut self, cx: &mut Context<Self>) {
        self.touch.wait = Some(cx.spawn(async move |this, cx| {
            let mut last = Instant::now();
            loop {
                cx.background_executor().timer(Duration::from_millis(7)).await;
                let past = last.elapsed().as_secs_f32() * 1000.;
                last = Instant::now();
                let going = this.update(cx, |board, cx| {
                    let speed = board.touch.speed;
                    board.scroll(speed.map(|speed| px(speed * past)), cx);
                    board.touch.speed = speed * 0.997f32.powf(past);
                    speed.x.hypot(speed.y) > 0.03
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        }));
    }
}

fn sample(finger: Finger) -> Sample {
    Sample { phase: finger.phase, at: finger.at, press: 0.5, eraser: false, barrel: false }
}
