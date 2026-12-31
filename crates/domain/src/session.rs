use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Idle,
    Preparing,
    Recording,
    Finishing,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    SelectSource,
    Cancel,
    Start,
    Captured,
    Stop,
    Saved,
    Finish,
    EngineCrashed,
}

/// Ciclo de una sesión. Sigue las transiciones verificadas en `specs/session/Session.tla`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub state: State,
    pub captured: u64,
    pub saved: u64,
    pub restarts: u32,
    max_restarts: u32,
}

impl Session {
    pub fn new(max_restarts: u32) -> Self {
        Self {
            state: State::Idle,
            captured: 0,
            saved: 0,
            restarts: 0,
            max_restarts,
        }
    }

    pub fn active(&self) -> bool {
        matches!(self.state, State::Preparing | State::Recording | State::Finishing)
    }

    /// Aplica un evento. Devuelve `false`, sin cambiar nada, si no corresponde al estado actual.
    pub fn apply(&mut self, event: Event) -> bool {
        use State::*;
        match (self.state, event) {
            (Idle, Event::SelectSource) => self.state = Preparing,
            (Preparing, Event::Cancel) => *self = Self::new(self.max_restarts),
            (Preparing, Event::Start) => self.state = Recording,
            (Recording, Event::Captured) => self.captured += 1,
            // Al detener puede quedar un último trozo por entregar.
            (Finishing, Event::Captured) => self.captured += 1,
            (Recording, Event::Stop) => self.state = Finishing,
            (Recording | Finishing, Event::Saved) if self.saved < self.captured => self.saved += 1,
            (Finishing, Event::Finish) if self.saved == self.captured => self.state = Done,
            (Preparing | Recording | Finishing, Event::EngineCrashed) => {
                if self.restarts < self.max_restarts {
                    self.restarts += 1;
                } else {
                    self.state = Failed;
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn camino_normal() {
        let mut s = Session::new(2);
        for e in [Event::SelectSource, Event::Start, Event::Captured, Event::Stop] {
            assert!(s.apply(e));
        }
        assert!(!s.apply(Event::Finish), "falta guardar un trozo");
        assert!(s.apply(Event::Saved) && s.apply(Event::Finish));
        assert_eq!(s.state, State::Done);
    }

    #[test]
    fn se_rinde_tras_agotar_los_reinicios() {
        let mut s = Session::new(2);
        s.apply(Event::SelectSource);
        s.apply(Event::EngineCrashed);
        s.apply(Event::EngineCrashed);
        assert_eq!(s.state, State::Preparing);
        s.apply(Event::EngineCrashed);
        assert_eq!(s.state, State::Failed);
    }

    proptest! {
        #[test]
        fn nunca_termina_con_audio_sin_guardar(events in prop::collection::vec(0u8..8, 0..200)) {
            let mut s = Session::new(2);
            for e in events {
                let e = [Event::SelectSource, Event::Cancel, Event::Start, Event::Captured, Event::Stop, Event::Saved, Event::Finish, Event::EngineCrashed][e as usize];
                let before = s.clone();
                if !s.apply(e) { prop_assert_eq!(&s, &before); }
                prop_assert!(s.saved <= s.captured);
                prop_assert!(s.state != State::Done || s.saved == s.captured);
                prop_assert!(s.restarts <= 2);
            }
        }
    }
}
