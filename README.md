# plato-session — Agent Session Management

Track agent sessions from onboarding through active use to termination. Checkpoint/restore, event history, and key-value state — everything needed to persist and resume an agent's work.

**Part of the [Plato](https://github.com/SuperInstance/plato-shell) ecosystem.**

## What This Gives You

- **Session lifecycle** — Onboarding → Active → Suspended → Terminated
- **Key-value state** — arbitrary state storage per session
- **Event history** — timestamped events with type and details
- **Checkpoint/restore** — serialize a session snapshot, restore it later
- **Serde-compatible** — serialize sessions to JSON for persistence

## Quick Start

```rust
use plato_session::SessionManager;

let mut manager = SessionManager::new();

// Create a session
let session = manager.create("agent-1");
session.set_state("current_task", "data-analysis");
session.set_state("model", "glm-5.1");

// Record events
session.record_event("task_started", "Analyzing dataset X");
session.record_event("anomaly_found", "Outlier at index 42");

// Suspend and checkpoint
let checkpoint = session.checkpoint();
let json = serde_json::to_string(&checkpoint)?;

// Resume later
manager.restore(checkpoint)?;
```

## API Reference

| Type | Description |
|------|-------------|
| `Session` | Agent session with phase, state, events, timestamps |
| `SessionManager` | Create, lookup, suspend, resume, terminate sessions |
| `SessionId` | Unique identifier (timestamp + counter) |
| `SessionPhase` | Onboarding, Active, Suspended, Terminated |
| `SessionEvent` | Timestamped event with type and details |
| `SessionCheckpoint` | Serializable snapshot for persistence |

## How It Fits

Wraps every agent interaction in a managed session. Used by [plato-shell](https://github.com/SuperInstance/plato-shell) for session continuity, [plato-memory](https://github.com/SuperInstance/plato-memory) for state persistence, and [plato-observe](https://github.com/SuperInstance/plato-observe) for event tracking.

## Installation

```toml
[dependencies]
plato-session = "0.1"
```

## License

MIT
