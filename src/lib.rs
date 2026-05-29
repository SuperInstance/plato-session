use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Unique session identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(String);

impl SessionId {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        SessionId(format!("sess-{}-{}", ts, count))
    }
}

/// Phases a session can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionPhase {
    Onboarding,
    Active,
    Suspended,
    Terminated,
}

/// An event recorded in a session's history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEvent {
    pub timestamp: u64,
    pub event_type: String,
    pub details: String,
}

/// A serialisable snapshot for persistence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionCheckpoint {
    pub session: Session,
    pub checkpoint_at: u64,
    pub version: u32,
}

/// An agent session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: SessionId,
    pub agent_id: String,
    pub phase: SessionPhase,
    pub started_at: u64,
    pub last_active: u64,
    state: HashMap<String, String>,
    events: Vec<SessionEvent>,
}

impl Session {
    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    fn new(agent_id: &str) -> Self {
        let ts = Self::now();
        Session {
            id: SessionId::new(),
            agent_id: agent_id.to_owned(),
            phase: SessionPhase::Onboarding,
            started_at: ts,
            last_active: ts,
            state: HashMap::new(),
            events: Vec::new(),
        }
    }

    pub fn set_state(&mut self, key: &str, value: &str) {
        self.last_active = Self::now();
        self.state.insert(key.to_owned(), value.to_owned());
    }

    pub fn get_state(&self, key: &str) -> Option<&str> {
        self.state.get(key).map(|s| s.as_str())
    }

    pub fn add_event(&mut self, event: &str) {
        self.last_active = Self::now();
        self.events.push(SessionEvent {
            timestamp: Self::now(),
            event_type: event.to_owned(),
            details: String::new(),
        });
    }

    pub fn history(&self) -> &[SessionEvent] {
        &self.events
    }
}

/// Manages agent sessions.
#[derive(Debug)]
pub struct SessionManager {
    sessions: HashMap<SessionId, Session>,
}

#[derive(Debug)]
pub enum SessionError {
    NotFound,
    InvalidPhase(&'static str),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::NotFound => write!(f, "session not found"),
            SessionError::InvalidPhase(msg) => write!(f, "invalid phase: {msg}"),
        }
    }
}
impl std::error::Error for SessionError {}

type Result<T> = std::result::Result<T, SessionError>;

impl SessionManager {
    pub fn new() -> Self {
        SessionManager {
            sessions: HashMap::new(),
        }
    }

    pub fn create(&mut self, agent_id: &str) -> SessionId {
        let session = Session::new(agent_id);
        let id = session.id.clone();
        self.sessions.insert(id.clone(), session);
        id
    }

    pub fn get(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    pub fn get_mut(&mut self, id: &SessionId) -> Option<&mut Session> {
        self.sessions.get_mut(id)
    }

    pub fn resume(&mut self, id: &SessionId) -> Result<&Session> {
        let session = self.sessions.get_mut(id).ok_or(SessionError::NotFound)?;
        if session.phase != SessionPhase::Suspended {
            return Err(SessionError::InvalidPhase("can only resume suspended sessions"));
        }
        session.phase = SessionPhase::Active;
        session.last_active = Session::now();
        Ok(self.sessions.get(id).unwrap())
    }

    pub fn suspend(&mut self, id: &SessionId) -> Result<()> {
        let session = self.sessions.get_mut(id).ok_or(SessionError::NotFound)?;
        if session.phase != SessionPhase::Active {
            return Err(SessionError::InvalidPhase("can only suspend active sessions"));
        }
        session.phase = SessionPhase::Suspended;
        session.last_active = Session::now();
        Ok(())
    }

    pub fn terminate(&mut self, id: &SessionId) -> Result<()> {
        let session = self.sessions.get_mut(id).ok_or(SessionError::NotFound)?;
        if session.phase == SessionPhase::Terminated {
            return Err(SessionError::InvalidPhase("session already terminated"));
        }
        session.phase = SessionPhase::Terminated;
        session.last_active = Session::now();
        Ok(())
    }

    pub fn active_sessions(&self) -> Vec<&Session> {
        self.sessions
            .values()
            .filter(|s| s.phase == SessionPhase::Active || s.phase == SessionPhase::Onboarding)
            .collect()
    }

    pub fn checkpoint(&self, id: &SessionId) -> SessionCheckpoint {
        let session = self.sessions.get(id).expect("session not found");
        SessionCheckpoint {
            session: session.clone(),
            checkpoint_at: Session::now(),
            version: 1,
        }
    }

    pub fn restore(&mut self, checkpoint: SessionCheckpoint) -> SessionId {
        let id = checkpoint.session.id.clone();
        self.sessions.insert(id.clone(), checkpoint.session);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_manager() -> SessionManager {
        SessionManager::new()
    }

    #[test]
    fn create_session() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-1");
        let s = mgr.get(&id).unwrap();
        assert_eq!(s.agent_id, "agent-1");
        assert_eq!(s.phase, SessionPhase::Onboarding);
    }

    #[test]
    fn get_session_by_id() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-x");
        assert!(mgr.get(&id).is_some());
        let fake = SessionId("nope".into());
        assert!(mgr.get(&fake).is_none());
    }

    #[test]
    fn resume_session() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-r");
        // make it active first
        mgr.sessions.get_mut(&id).unwrap().phase = SessionPhase::Active;
        mgr.suspend(&id).unwrap();
        let s = mgr.resume(&id).unwrap();
        assert_eq!(s.phase, SessionPhase::Active);
    }

    #[test]
    fn suspend_session() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-s");
        mgr.sessions.get_mut(&id).unwrap().phase = SessionPhase::Active;
        mgr.suspend(&id).unwrap();
        assert_eq!(mgr.get(&id).unwrap().phase, SessionPhase::Suspended);
    }

    #[test]
    fn terminate_session() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-t");
        mgr.terminate(&id).unwrap();
        assert_eq!(mgr.get(&id).unwrap().phase, SessionPhase::Terminated);
    }

    #[test]
    fn active_sessions_list() {
        let mut mgr = fresh_manager();
        let id1 = mgr.create("a1");
        let id2 = mgr.create("a2");
        // onboarding counts as active
        assert_eq!(mgr.active_sessions().len(), 2);
        // suspend one
        mgr.sessions.get_mut(&id1).unwrap().phase = SessionPhase::Active;
        mgr.suspend(&id1).unwrap();
        assert_eq!(mgr.active_sessions().len(), 1);
        // terminate the other
        mgr.terminate(&id2).unwrap();
        assert!(mgr.active_sessions().is_empty());
    }

    #[test]
    fn set_and_get_state() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-st");
        mgr.get_mut(&id).unwrap().set_state("key1", "value1");
        assert_eq!(mgr.get_mut(&id).unwrap().get_state("key1"), Some("value1"));
        assert_eq!(mgr.get_mut(&id).unwrap().get_state("missing"), None);
    }

    #[test]
    fn add_event_to_history() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-ev");
        mgr.get_mut(&id).unwrap().add_event("login");
        let h = mgr.get(&id).unwrap().history();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].event_type, "login");
    }

    #[test]
    fn history_returns_events() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-hist");
        let s = mgr.get_mut(&id).unwrap();
        s.add_event("e1");
        s.add_event("e2");
        s.add_event("e3");
        let h = mgr.get(&id).unwrap().history();
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].event_type, "e1");
        assert_eq!(h[2].event_type, "e3");
    }

    #[test]
    fn checkpoint_serializes_session() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-cp");
        mgr.get_mut(&id).unwrap().set_state("k", "v");
        let cp = mgr.checkpoint(&id);
        assert_eq!(cp.version, 1);
        // round-trip through JSON
        let json = serde_json::to_string(&cp).unwrap();
        let cp2: SessionCheckpoint = serde_json::from_str(&json).unwrap();
        assert_eq!(cp2.session.id, id);
        assert_eq!(cp2.session.get_state("k"), Some("v"));
    }

    #[test]
    fn restore_from_checkpoint() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-rs");
        mgr.get_mut(&id).unwrap().set_state("persisted", "yes");
        let cp = mgr.checkpoint(&id);
        // new manager
        let mut mgr2 = fresh_manager();
        let restored = mgr2.restore(cp);
        let s = mgr2.get(&restored).unwrap();
        assert_eq!(s.get_state("persisted"), Some("yes"));
    }

    #[test]
    fn unique_session_ids() {
        let mut mgr = fresh_manager();
        let id1 = mgr.create("a");
        let id2 = mgr.create("a");
        assert_ne!(id1, id2);
    }

    #[test]
    fn suspended_not_in_active_list() {
        let mut mgr = fresh_manager();
        let id = mgr.create("agent-sus");
        mgr.sessions.get_mut(&id).unwrap().phase = SessionPhase::Active;
        mgr.suspend(&id).unwrap();
        assert!(mgr.active_sessions().is_empty());
    }
}
