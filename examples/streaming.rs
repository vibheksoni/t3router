//! Demonstrates streaming chat with token-by-token output using send_stream().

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

    println!("=== Streaming Chat ===\n");
    println!("User: Write a short poem about the ocean.\n");
    print!("Assistant: ");
    use std::io::Write;
    std::io::stdout().flush()?;

    let response = client
        .send_stream(
            "gemini-2.5-flash-lite",
            Some(Message::new(
                Type::User,
                "Write a short poem about the ocean.".to_string(),
            )),
            Some(Config::new()),
            |delta| {
                print!("{}", delta);
                std::io::stdout().flush().ok();
            },
        )
        .await?;

    println!("\n\n=== Full Response ===");
    println!("{}\n", response.content);

    Ok(())
}
