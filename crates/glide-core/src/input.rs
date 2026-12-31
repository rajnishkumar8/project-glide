//! Screen coordinates are physical pixels, with exclusive right/bottom edges.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);
impl Stop {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release)
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
pub type Point = [i32; 2];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region(pub [i32; 4]);
impl Region {
    pub fn contains(self, [x, y]: Point) -> bool {
        let [l, t, r, b] = self.0;
        l <= x && x < r && t <= y && y < b
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gesture {
    Palette(String),
    Click(Point),
    DoubleClick(Point),
    Scroll(Point, i32),
    Page(bool),
    Stroke(Vec<Point>),
    Text(String),
    DocumentStart,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub pid: u32,
    pub area: Region,
    pub gesture: Gesture,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    View,
    Edit,
    NeedsReview,
}
impl Request {
    pub fn risk(&self) -> Risk {
        match self.gesture {
            Gesture::Page(_) | Gesture::Scroll(..) => Risk::View,
            Gesture::Stroke(_) => Risk::Edit,
            _ => Risk::NeedsReview,
        }
    }
    pub fn valid(&self) -> bool {
        let [l, t, r, b] = self.area.0;
        if self.pid == 0
            || l >= r
            || t >= b
            || self.area.0.iter().any(|v| v.unsigned_abs() > 100_000)
        {
            return false;
        }
        let inside = |p| self.area.contains(p);
        match &self.gesture {
            Gesture::Click(p) | Gesture::DoubleClick(p) => inside(*p),
            Gesture::Scroll(p, n) => inside(*p) && (1..=10).contains(&n.unsigned_abs()),
            Gesture::Text(s) => !s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control),
            Gesture::Palette(name) => {
                matches!(name.as_str(), "Orange" | "Indigo" | "Turquoise" | "Green")
            }
            Gesture::Page(_) | Gesture::DocumentStart => true,
            Gesture::Stroke(path) => {
                (2..=1024).contains(&path.len())
                    && path.iter().copied().all(inside)
                    && (1..=8000)
                        .contains(&path.windows(2).map(|s| distance(s[0], s[1])).sum::<i64>())
            }
        }
    }
}
fn distance(a: Point, b: Point) -> i64 {
    i64::from(a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])))
}
/// Stream samples without allocating a second path. Skip degenerate segments.
pub fn samples(path: &[Point]) -> impl Iterator<Item = Point> + '_ {
    path.windows(2).flat_map(|s| {
        let [a, b] = [s[0], s[1]];
        let n = (distance(a, b) + 3) / 4;
        (1..=n).map(move |i| {
            std::array::from_fn(|k| {
                let start = i64::from(a[k]);
                (start + (i64::from(b[k]) - start) * i / n) as i32
            })
        })
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn req(gesture: Gesture) -> Request {
        Request {
            pid: 4,
            area: Region([-10, 0, 20, 30]),
            gesture,
        }
    }
    #[test]
    fn edges_and_sizes() {
        assert!(req(Gesture::Click([-10, 0])).valid());
        for g in [
            Gesture::DoubleClick([20, 0]),
            Gesture::Scroll([1, 1], 0),
            Gesture::Text("a\nb".into()),
            Gesture::Stroke(vec![[1, 1], [1, 30]]),
            Gesture::Stroke(vec![[1, 1]; 2]),
        ] {
            assert!(!req(g).valid());
        }
        assert_eq!(req(Gesture::Click([0, 0])).risk(), Risk::NeedsReview)
    }
    #[test]
    fn stop_preempts_input_and_rejects_queued_steps() {
        use crate::*;
        use std::{sync::mpsc, thread, time::Duration};
        struct Blocking(mpsc::Sender<Stop>);
        impl PlatformDriver for Blocking {
            fn dispatch(&mut self, _: &Action) -> Result<Outcome, DriverError> {
                panic!("input bypassed guard")
            }
            fn input(&mut self, _: &Request, stop: &Stop) -> Result<Outcome, DriverError> {
                self.0.send(stop.clone()).unwrap();
                for _ in 0..1000 {
                    if stop.cancelled() {
                        return Err(DriverError::Os("cancelled".into()));
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                panic!("stop blocked by dispatch");
            }
        }
        let engine = Engine::default();
        let (tx, rx) = mpsc::channel();
        let mut driver = Blocking(tx);
        let action = Action::Input(req(Gesture::Click([0, 0])));
        for mode in [Mode::Observe, Mode::Guide] {
            assert_eq!(
                engine.dispatch(engine.begin(mode), &action, &mut driver),
                Err(Rejection::ModeDenied)
            );
        }
        let token = engine.begin(Mode::Agent);
        assert_eq!(
            engine.dispatch(
                token,
                &Action::Input(req(Gesture::Click([20, 1]))),
                &mut driver
            ),
            Err(Rejection::InvalidAction)
        );
        let clone = engine.clone();
        let work = thread::spawn(move || {
            assert!(matches!(
                clone.dispatch(token, &action, &mut driver),
                Err(Rejection::Driver(_))
            ));
            assert_eq!(
                clone.dispatch(token, &action, &mut driver),
                Err(Rejection::StaleSession)
            );
        });
        let signal = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        engine.stop();
        assert!(signal.cancelled());
        work.join().unwrap();
    }
    #[test]
    fn continuous_path() {
        let path = [[-9, 10], [-9, 10], [12, 1], [1, 28]];
        let mut last = path[0];
        for p in samples(&path) {
            assert!((1..=4).contains(&distance(last, p)));
            last = p;
        }
        assert_eq!(last, path[3]);
    }
}
