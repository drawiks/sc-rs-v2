use serde::Deserialize;

use super::User;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Conversation {
    pub id: Option<String>,
    pub last_message: Option<Message>,
    pub read: Option<bool>,
    pub started_at: Option<String>,
    pub summary: Option<String>,
    #[serde(default)]
    pub users: Vec<User>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Message {
    pub id: Option<String>,
    pub content: Option<String>,
    pub conversation_id: Option<String>,
    pub sender: Option<User>,
    pub sender_urn: Option<String>,
    pub sender_type: Option<String>,
    pub sent_at: Option<String>,
}
