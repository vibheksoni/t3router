//! Demonstrates switching between different models mid-conversation while preserving context.

use dotenv::dotenv;
use t3router::t3::client::Client;
use t3router::t3::config::Config;
use t3router::t3::message::{Message, Type};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    let cookies = std::env::var("COOKIES").expect("COOKIES not set");
    let convex_session_id = std::env::var("CONVEX_SESSION_ID").expect("CONVEX_SESSION_ID not set");

    let mut client = Client::new(cookies, convex_session_id);
    client.warmup().await?;

    println!("=== Model Switching Mid-Conversation ===\n");

    client.new_conversation();

    println!("--- Turn 1: gemini-2.5-flash-lite ---");
    let response1 = client
        .send(
            "gemini-2.5-flash-lite",
            Some(Message::new(
                Type::User,
                "I'm thinking of a word: 'serendipity'. Can you use it in a sentence?".to_string(),
            )),
            Some(Config::new()),
        )
        .await?;

    println!("User: I'm thinking of a word: 'serendipity'. Can you use it in a sentence?");
    println!("Assistant: {}\n", response1.content);

    println!("--- Turn 2: claude-4-sonnet (context preserved) ---");
    let response2 = client
        .send(
            "claude-4-sonnet",
            Some(Message::new(
                Type::User,
                "Now use that same word in a question.".to_string(),
            )),
            Some(Config::new()),
        )
        .await?;

    println!("User: Now use that same word in a question.");
    println!("Assistant: {}\n", response2.content);

    println!("--- Turn 3: gemini-2.5-flash-lite (switching back) ---");
    let response3 = client
        .send(
            "gemini-2.5-flash-lite",
            Some(Message::new(
                Type::User,
                "Can you rhyme with the word from the first turn?".to_string(),
            )),
            Some(Config::new()),
        )
        .await?;

    println!("User: Can you rhyme with the word from the first turn?");
    println!("Assistant: {}\n", response3.content);

    println!("=== Summary ===");
    println!("Conversation maintained across 3 model switches with full context.");

    Ok(())
}
