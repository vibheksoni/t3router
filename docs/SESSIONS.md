# Session Persistence

t3router persists conversation state to disk so sessions can be resumed across restarts. This document covers the serialization format, backward compatibility, and programmatic API.

## SavedSession

The top-level serialization struct.

```rust
use t3router::t3::session::SavedSession;
```

### Fields

| Field | Type | Description |
|---|---|---|
| `thread_id` | `String` | Thread identifier used with t3.chat |
| `model` | `String` | Model name used for the session |
| `messages` | `Vec<SavedMessage>` | Serialized message history |
| `updated_at` | `i64` | Unix timestamp of last save |

### Serialization Format

```json
{
  "thread_id": "550e8400-e29b-41d4-a716-446655440000",
  "model": "kimi-k2.5",
  "messages": [
    {
      "role": "user",
      "content": "Draw a cat",
      "content_type": "text",
      "image_url": null,
      "base64_data": null
    },
    {
      "role": "assistant",
      "content": "https://t3.chat/generated/cat.png",
      "content_type": "image",
      "image_url": "https://t3.chat/generated/cat.png",
      "base64_data": null
    }
  ],
  "updated_at": 1753324800
}
```

### from_client

```rust
pub fn from_client(thread_id: &str, model: &str, messages: &[Message]) -> Self
```

Builds a `SavedSession` from live `Client` state. Maps enum values to strings:
- `Type::User` → `"user"`, `Type::Assistant` → `"assistant"`
- `ContentType::Text` → `"text"`, `ContentType::Image` → `"image"`

Sets `updated_at` to the current UTC timestamp.

### into_messages

```rust
pub fn into_messages(&self) -> Vec<Message>
```

Reconstructs `Message` objects from persisted data. For image messages (`content_type == "image"`), uses `Message::new_image` with the stored URL and base64 data. For text messages, uses `Message::new`.

## SavedMessage

Serialized form of a single message.

| Field | Type | Serde Attribute | Description |
|---|---|---|---|
| `role` | `String` | — | `"user"` or `"assistant"` |
| `content` | `String` | — | Text content or image URL |
| `content_type` | `String` | `#[serde(default)]` | `"text"` or `"image"` |
| `image_url` | `Option<String>` | `#[serde(default)]` | Image URL for image messages |
| `base64_data` | `Option<String>` | `#[serde(default)]` | Base64-encoded image data |

## Backward Compatibility

The `#[serde(default)]` attribute on `content_type`, `image_url`, and `base64_data` ensures that session files created by older versions of t3router (before image support) can still be loaded.

When deserializing an old session file:
- Missing `content_type` defaults to `"text"`
- Missing `image_url` defaults to `None`
- Missing `base64_data` defaults to `None`

This means old sessions with only text messages load correctly without any migration step.

## Session Functions

### default_session_path

```rust
pub fn default_session_path() -> std::path::PathBuf
```

Returns the path where sessions are stored: `~/.t3router/session.json`. Falls back to `./.t3router/session.json` if the home directory cannot be determined.

### save_session

```rust
pub fn save_session(session: &SavedSession) -> Result<(), Box<dyn std::error::Error>>
```

Saves a session to `default_session_path()`:
1. Creates the `.t3router` directory if it does not exist.
2. Serializes the session as pretty-printed JSON.
3. Writes the JSON to `session.json`.

### load_session

```rust
pub fn load_session() -> Result<Option<SavedSession>, Box<dyn std::error::Error>>
```

Loads a session from `default_session_path()`:
- Returns `Ok(None)` if no session file exists.
- Returns `Ok(Some(session))` if the file exists and deserializes successfully.
- Returns `Err` if the file exists but cannot be read or parsed.

## Programmatic Save and Resume

### Saving a Session

```rust
use t3router::t3::client::Client;
use t3router::t3::message::{Message, Type};
use t3router::t3::session::{SavedSession, save_session};

let mut client = Client::new(cookies, convex_session_id);
client.warmup().await?;

let _ = client
    .send("kimi-k2.5", Some(Message::new(Type::User, "Hello".to_string())), None)
    .await?;

if let Some(thread_id) = client.get_thread_id() {
    let session = SavedSession::from_client(thread_id, "kimi-k2.5", client.get_messages());
    save_session(&session)?;
}
```

### Resuming a Session

```rust
use t3router::t3::client::Client;
use t3router::t3::session::load_session;

let mut client = Client::new(cookies, convex_session_id);
client.warmup().await?;

if let Ok(Some(session)) = load_session() {
    let model = session.model.clone();
    let thread_id = session.thread_id.clone();
    let messages = session.into_messages();
    client.resume_conversation(thread_id, messages);
    println!("Resumed session with model: {model}");
}
```

### Using resume_conversation

```rust
pub fn resume_conversation(&mut self, thread_id: String, messages: Vec<Message>)
```

Sets the thread ID and replaces the message history. The next `send()` call will continue the conversation in the same t3.chat thread, with full message context restored.

## REPL Auto-Save and Resume

### Auto-Save Behavior

The REPL (`t3chat` binary) automatically saves the session after every assistant response. The save happens on a background thread via `std::thread::spawn` to avoid blocking the REPL loop.

The session is also saved:
- When `/quit` or `/exit` is typed
- When Ctrl+C is pressed (before printing `Bye!`)
- When `/save` is explicitly invoked

### Resume Prompt on Startup

When the REPL starts, it checks for an existing session file at `~/.t3router/session.json`. If found, it prompts:

```
Found a saved session. Resume? (Y/n):
```

- Pressing Enter (empty input) or typing `y`/`Y` resumes the session
- Typing `n` starts a fresh conversation

The resumed session restores the thread ID, message history, and model name from the saved file.

### Manual Resume

The `/resume` command reloads the saved session at any time during a REPL session, replacing the current conversation state.
