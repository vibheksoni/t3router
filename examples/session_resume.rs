//! Demonstrates saving a chat session to disk and resuming it in a new client.

use dotenv::dotenv;
use t3router::t3::client::Client;
use t3router::t3::config::Config;
use t3router::t3::message::{Message, Type};
use t3router::t3::session::{SavedSession, load_session, save_session};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    let cookies = std::env::var("COOKIES").expect("COOKIES not set");
    let convex_session_id = std::env::var("CONVEX_SESSION_ID").expect("CONVEX_SESSION_ID not set");

    let mut client = Client::new(cookies.clone(), convex_session_id.clone());
    client.warmup().await?;

    println!("=== Session Save & Resume ===\n");

    let response = client
        .send(
            "gemini-2.5-flash-lite",
            Some(Message::new(
                Type::User,
                "My favorite number is 42. Remember that!".to_string(),
            )),
            Some(Config::new()),
        )
        .await?;

    println!("User: My favorite number is 42. Remember that!");
    println!("Assistant: {}\n", response.content);

    let thread_id = client.get_thread_id().unwrap().clone();
    let messages = client.get_messages().clone();
    let session = SavedSession::from_client(&thread_id, "gemini-2.5-flash-lite", &messages);
    save_session(&session)?;
    println!("Session saved to disk.\n");

    let loaded = load_session()?;
    if loaded.is_none() {
        println!("No session file found on disk.");
        return Ok(());
    }
    let loaded = loaded.unwrap();
    println!("Session loaded from disk.");
    println!("  Thread ID: {}", loaded.thread_id);
    println!("  Messages: {}\n", loaded.messages.len());

    let mut new_client = Client::new(cookies, convex_session_id);
    new_client.warmup().await?;

    let restored_messages = loaded.into_messages();
    new_client.resume_conversation(loaded.thread_id, restored_messages);

    let follow_up = client
        .send(
            "gemini-2.5-flash-lite",
            Some(Message::new(
                Type::User,
                "What is my favorite number?".to_string(),
            )),
            Some(Config::new()),
        )
        .await?;

    println!("User: What is my favorite number?");
    println!("Assistant: {}\n", follow_up.content);

    Ok(())
}
