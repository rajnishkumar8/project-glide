//! Platform-neutral action, session and provider contracts.
pub mod provider;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Observe, Guide, Agent }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session(u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App { Notepad, Calculator }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo { pub title: String, pub process_id: u32, pub bounds: [i32; 4] }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action { InspectForeground, ListWindows, Annotate(String), OpenApp(App) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome { Foreground(Option<WindowInfo>), Windows(Vec<WindowInfo>), AppStarted { process_id: u32 }, AnnotationShown }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverError { Unsupported, Os(String) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection { NoSession, StaleSession, ModeDenied, InvalidAction, Driver(DriverError) }

/// Drivers must implement bounded, synchronous dispatch, and must not perform
/// additional I/O after returning. Longer operations need a future cancellable API.
pub trait PlatformDriver { fn dispatch(&mut self, action: &Action) -> Result<Outcome, DriverError>; }

#[derive(Debug)]
struct State { generation: u64, mode: Option<Mode> }
#[derive(Clone, Debug)]
pub struct Engine(Arc<Mutex<State>>);
impl Default for Engine {
    fn default() -> Self { Self(Arc::new(Mutex::new(State { generation: 0, mode: None }))) }
}
impl Engine {
    pub fn begin(&self, mode: Mode) -> Session {
        let mut state = self.0.lock().expect("session lock poisoned");
        state.generation = state.generation.checked_add(1).expect("generation exhausted");
        state.mode = Some(mode);
        Session(state.generation)
    }
    /// Acknowledges stop after any currently in-flight bounded dispatch returns.
    /// All old tokens become invalid. Already executed actions are not undone.
    pub fn stop(&self) {
        let mut state = self.0.lock().expect("session lock poisoned");
        state.generation = state.generation.checked_add(1).expect("generation exhausted");
        state.mode = None;
    }
    fn authorize(state: &State, token: Session, action: &Action) -> Result<(), Rejection> {
        if token.0 != state.generation { return Err(Rejection::StaleSession); }
        let mode = state.mode.ok_or(Rejection::NoSession)?;
        match action {
            Action::InspectForeground | Action::ListWindows => Ok(()),
            Action::Annotate(_) if mode == Mode::Observe => Err(Rejection::ModeDenied),
            Action::Annotate(text) if text.trim().is_empty() || text.len() > 4096 => Err(Rejection::InvalidAction),
            Action::Annotate(_) => Ok(()),
            Action::OpenApp(_) if mode != Mode::Agent => Err(Rejection::ModeDenied),
            Action::OpenApp(_) => Ok(()),
        }
    }
    pub fn dispatch(&self, token: Session, action: &Action, driver: &mut dyn PlatformDriver) -> Result<Outcome, Rejection> {
        // Hold the gate across this bounded dispatch. Stop/new session cannot
        // acknowledge while an earlier action is still crossing the boundary.
        let state = self.0.lock().expect("session lock poisoned");
        Self::authorize(&state, token, action)?;
        driver.dispatch(action).map_err(Rejection::Driver)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)] struct Mock { calls: usize }
    impl PlatformDriver for Mock {
        fn dispatch(&mut self, _: &Action) -> Result<Outcome, DriverError> { self.calls += 1; Ok(Outcome::Foreground(None)) }
    }
    #[test] fn stop_invalidates_queued_work() {
        let engine = Engine::default(); let session = engine.begin(Mode::Agent); let mut d = Mock::default();
        engine.stop(); assert_eq!(engine.dispatch(session, &Action::InspectForeground, &mut d), Err(Rejection::StaleSession)); assert_eq!(d.calls, 0);
    }
    #[test] fn new_session_rejects_old_work() {
        let engine = Engine::default(); let old = engine.begin(Mode::Agent); let new = engine.begin(Mode::Guide); let mut d = Mock::default();
        assert_eq!(engine.dispatch(old, &Action::InspectForeground, &mut d), Err(Rejection::StaleSession));
        assert!(engine.dispatch(new, &Action::Annotate("Next".into()), &mut d).is_ok()); assert_eq!(d.calls, 1);
    }
    #[test] fn restricted_modes_cannot_open_apps() {
        let engine = Engine::default(); let mut d = Mock::default();
        for mode in [Mode::Observe, Mode::Guide] { let s = engine.begin(mode); assert_eq!(engine.dispatch(s, &Action::OpenApp(App::Notepad), &mut d), Err(Rejection::ModeDenied)); }
        assert_eq!(d.calls, 0);
    }
    #[test] fn invalid_annotation_never_reaches_driver() {
        let engine = Engine::default(); let s = engine.begin(Mode::Guide); let mut d = Mock::default();
        assert_eq!(engine.dispatch(s, &Action::Annotate(" ".into()), &mut d), Err(Rejection::InvalidAction)); assert_eq!(d.calls, 0);
    }
}
