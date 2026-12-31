use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Observe, Guide, Agent }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session(u64);
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action { ObserveScreen, Annotate(String), OpenApp(String) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection { NoSession, StaleSession, ModeDenied, InvalidAction, DriverUnavailable }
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
    pub fn stop(&self) {
        let mut state = self.0.lock().expect("session lock poisoned");
        state.generation = state.generation.checked_add(1).expect("generation exhausted");
        state.mode = None;
    }
    // Validation is currently a dry-run. Real dispatch must revalidate atomically
    // at the driver boundary; this check alone does not authorize later I/O.
    pub fn validate(&self, token: Session, action: &Action) -> Result<(), Rejection> {
        let state = self.0.lock().expect("session lock poisoned");
        if token.0 != state.generation { return Err(Rejection::StaleSession); }
        let mode = state.mode.ok_or(Rejection::NoSession)?;
        match action {
            Action::ObserveScreen => Ok(()),
            Action::Annotate(text) if mode != Mode::Observe && !text.trim().is_empty() && text.len() <= 4096 => Ok(()),
            Action::Annotate(_) if mode == Mode::Observe => Err(Rejection::ModeDenied),
            Action::Annotate(_) => Err(Rejection::InvalidAction),
            Action::OpenApp(name) if mode != Mode::Agent => { let _ = name; Err(Rejection::ModeDenied) },
            Action::OpenApp(name) if matches!(name.as_str(), "notepad" | "calculator") => Err(Rejection::DriverUnavailable),
            Action::OpenApp(_) => Err(Rejection::InvalidAction),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn stop_invalidates_work() {
        let e = Engine::default(); let s = e.begin(Mode::Agent);
        e.stop(); assert_eq!(e.validate(s, &Action::ObserveScreen), Err(Rejection::StaleSession));
    }
    #[test] fn newer_session_invalidates_prior_token() {
        let e = Engine::default(); let old = e.begin(Mode::Agent); let current = e.begin(Mode::Guide);
        assert_eq!(e.validate(old, &Action::ObserveScreen), Err(Rejection::StaleSession));
        assert!(e.validate(current, &Action::Annotate("Next".into())).is_ok());
    }
    #[test] fn observe_cannot_act() {
        let e = Engine::default(); let s = e.begin(Mode::Observe);
        assert_eq!(e.validate(s, &Action::OpenApp("notepad".into())), Err(Rejection::ModeDenied));
    }
    #[test] fn executor_fails_closed() {
        let e = Engine::default(); let s = e.begin(Mode::Agent);
        assert_eq!(e.validate(s, &Action::OpenApp("notepad".into())), Err(Rejection::DriverUnavailable));
        assert_eq!(e.validate(s, &Action::OpenApp("unknown".into())), Err(Rejection::InvalidAction));
    }
}
