use serde::{Deserialize, Serialize};

use super::message::{ContentType, Message, Type};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub thread_id: String,
    pub model: String,
    pub messages: Vec<SavedMessage>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub base64_data: Option<String>,
}

impl SavedSession {
    ///
    /// Builds a `SavedSession` from a thread ID, model name, and message slice.
    ///
    /// # Arguments
    /// * `thread_id`: `&str` - The thread identifier.
    /// * `model`: `&str` - The model name used for the session.
    /// * `messages`: `&[Message]` - The messages to persist.
    ///
    /// # Returns
    /// * `Self` - A `SavedSession` ready for serialization.
    ///
    pub fn from_client(thread_id: &str, model: &str, messages: &[Message]) -> Self {
        Self {
            thread_id: thread_id.to_string(),
            model: model.to_string(),
            messages: messages
                .iter()
                .map(|m| SavedMessage {
                    role: match m.role {
                        Type::User => "user".to_string(),
                        Type::Assistant => "assistant".to_string(),
                    },
                    content: m.content.clone(),
                    content_type: match m.content_type {
                        ContentType::Text => "text".to_string(),
                        ContentType::Image => "image".to_string(),
                    },
                    image_url: m.image_url.clone(),
                    base64_data: m.base64_data.clone(),
                })
                .collect(),
            updated_at: chrono::Utc::now().timestamp(),
        }
    }

    ///
    /// Reconstructs a `Vec<Message>` from the persisted session messages.
    ///
    /// # Returns
    /// * `Vec<Message>` - Messages restored with their original content type and image data.
    ///
    pub fn into_messages(&self) -> Vec<Message> {
        self.messages
            .iter()
            .map(|m| {
                let role = if m.role == "assistant" {
                    Type::Assistant
                } else {
                    Type::User
                };
                if m.content_type == "image" {
                    Message::new_image(
                        role,
                        m.image_url.clone().unwrap_or_else(|| m.content.clone()),
                        m.base64_data.clone(),
                    )
                } else {
                    Message::new(role, m.content.clone())
                }
            })
            .collect()
    }
}

pub fn default_session_path() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".t3router")
        .join("session.json")
}

pub fn save_session(session: &SavedSession) -> Result<(), Box<dyn std::error::Error>> {
    let path = default_session_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(session)?;
    std::fs::write(path, json)?;
    Ok(())
}

pub fn load_session() -> Result<Option<SavedSession>, Box<dyn std::error::Error>> {
    let path = default_session_path();
    if !path.exists() {
        return Ok(None);
    }
    let json = std::fs::read_to_string(path)?;
    Ok(Some(serde_json::from_str(&json)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::t3::message::{Message, Type};

    #[test]
    fn roundtrip_saved_session() {
        let messages = vec![
            Message::new(Type::User, "Hello".to_string()),
            Message::new(Type::Assistant, "Hi".to_string()),
        ];
        let session = SavedSession::from_client("thread-1", "kimi-k2.5", &messages);
        let restored = session.into_messages();
        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].content, "Hello");
        assert_eq!(restored[1].content, "Hi");
    }

    #[test]
    fn roundtrip_image_session() {
        let messages = vec![
            Message::new(Type::User, "draw a cat".to_string()),
            Message::new_image(
                Type::Assistant,
                "https://example.com/cat.png".to_string(),
                Some("base64data".to_string()),
            ),
        ];
        let session = SavedSession::from_client("thread-img", "gpt-image-1", &messages);
        let json = serde_json::to_string(&session).unwrap();
        let restored: SavedSession = serde_json::from_str(&json).unwrap();
        let restored_msgs = restored.into_messages();
        assert_eq!(restored_msgs.len(), 2);
        assert_eq!(restored_msgs[1].content, "https://example.com/cat.png");
        assert!(matches!(restored_msgs[1].content_type, ContentType::Image));
        assert_eq!(
            restored_msgs[1].image_url,
            Some("https://example.com/cat.png".to_string())
        );
        assert_eq!(restored_msgs[1].base64_data, Some("base64data".to_string()));
    }
}
