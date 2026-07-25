# Streaming Guide

t3router supports real-time streaming of text responses from t3.chat models. This document covers the streaming API, internals, and usage patterns.

## send_stream()

Streams text deltas as they arrive from the SSE response. The callback is invoked for each text chunk during streaming.

```rust
use t3router::t3::client::Client;
use t3router::t3::message::{Message, Type};

let mut client = Client::new(cookies, convex_session_id);
client.warmup().await?;

let response = client
    .send_stream(
        "claude-4-sonnet",
        Some(Message::new(Type::User, "Explain async Rust.".to_string())),
        None,
        |delta| {
            print!("{delta}");
            use std::io::Write;
            std::io::stdout().flush().unwrap();
        },
    )
    .await?;

println!("\n\nFull response: {}", response.content);
```

### Signature

```rust
pub async fn send_stream<F>(
    &mut self,
    model: &str,
    new_message: Option<Message>,
    config: Option<Config>,
    on_text_delta: F,
) -> Result<Message, wreq::Error>
where
    F: FnMut(&str),
```

The callback receives `&str` slices of text deltas. The full response is accumulated internally and returned as a `Message` when the stream completes.

## send_with_credits_stream()

Combines streaming with credit tracking. Fetches balance before streaming, streams text deltas, then polls for credit deduction after the stream completes.

```rust
use t3router::t3::client::Client;
use t3router::t3::config::Config;
use t3router::t3::message::{Message, Type};

let mut client = Client::new(cookies, convex_session_id);
client.warmup().await?;

let config = Config {
    track_credits: true,
    ..Config::new()
};

let response = client
    .send_with_credits_stream(
        "kimi-k2.5",
        Some(Message::new(Type::User, "Write a haiku.".to_string())),
        Some(config),
        |delta| {
            print!("{delta}");
            use std::io::Write;
            std::io::stdout().flush().unwrap();
        },
    )
    .await?;

println!();

if let Some(deducted) = response.credits_deducted {
    println!("Credits used: {deducted:.4}");
}
if let Some(after) = response.credits_after {
    println!("Remaining balance: {after:.2}");
}
```

### Signature

```rust
pub async fn send_with_credits_stream<F>(
    &mut self,
    model: &str,
    new_message: Option<Message>,
    config: Option<Config>,
    on_text_delta: F,
) -> Result<ChatResponse, Box<dyn std::error::Error>>
where
    F: FnMut(&str),
```

Returns a `ChatResponse` containing the full message, thread ID, model name, credit fields, and finish reason.

## SseAccumulator Internals

`SseAccumulator` is the internal struct that handles SSE parsing across TCP chunk boundaries.

### push_chunk

```rust
fn push_chunk<F: FnMut(&str)>(&mut self, chunk: &str, on_text_delta: &mut F)
```

Appends a raw chunk to the internal line buffer, then extracts and processes all complete lines (delimited by `\n`). Incomplete trailing data remains buffered for the next chunk.

This handles the case where a TCP chunk splits an SSE line in the middle:

```
Chunk 1: "data: {\"type\":\"text-delta\",\"delta\":\"Hel"
Chunk 2: "lo\"}\n"
```

After both chunks, the complete line `data: {"type":"text-delta","delta":"Hello"}` is processed.

### finish

```rust
fn finish<F: FnMut(&str)>(&mut self, on_text_delta: &mut F)
```

Called after the stream ends. Processes any remaining content in the line buffer that was not terminated by a newline.

### process_line

```rust
fn process_line<F: FnMut(&str)>(&mut self, line: &str, on_text_delta: &mut F)
```

Parses a single SSE line:

1. Strips the `data: ` prefix. Lines without this prefix are ignored.
2. Skips `[DONE]` sentinel.
3. Parses the remaining content as JSON.
4. Dispatches based on the `type` field.

## SSE Event Types

| Event Type | Handling |
|---|---|
| `text-delta` | Extracts text from `delta` (string), `delta.text` (object), `text` (string), or `content` (array). Appends to result and invokes callback. |
| `text` | Same extraction as `text-delta`. |
| `image-gen` | Extracts image URL from `url`, `content`, or `delta.url`. If the URL is a `data:image/...;base64,...` URI, captures the base64 portion separately. |
| `tool-output-available` | Extracts image URL from nested `output` object (`output.url`) or array entries with `url` fields. |
| `tool-output-partially-available` | Same as `tool-output-available`. |
| `finish` | Records `finishReason` or `finish_reason` from the JSON. |
| `step-finish` | Same as `finish`. |

## Streaming Pipeline Flow

```
send_stream()
  │
  ├─ prepare_send()          // append message, resolve thread_id + config
  │
  ├─ build_chat_body()       // construct JSON payload
  │
  ├─ post_chat()             // POST to https://t3.chat/api/chat
  │
  ├─ response.bytes_stream() // get wreq byte stream
  │
  ├─ loop {
  │    stream.next()         // await next chunk
  │    SseAccumulator::push_chunk(chunk, &mut callback)
  │  }
  │
  ├─ SseAccumulator::finish()  // flush remaining buffer
  │
  └─ finalize_from_accumulator()
       ├─ set finish_reason on client
       ├─ extract (text, image_url, base64) from accumulator
       ├─ set thread_id on client if new
       ├─ build assistant Message
       └─ push assistant Message to history
```

## Text Delta Extraction

The `extract_text_delta` function handles multiple JSON shapes returned by different models:

```json
{"type": "text-delta", "delta": "Hello"}
```

```json
{"type": "text-delta", "delta": {"text": "Hello"}}
```

```json
{"type": "text", "text": "Hello"}
```

```json
{"type": "text-delta", "content": [{"text": "Hello"}, {"text": " world"}]}
```

All four shapes produce the same accumulated text: `"Hello world"` (when concatenated across deltas).

## Image Handling in Streams

When a model generates an image, the SSE stream contains `image-gen` or `tool-output-available` events. The accumulator captures the image URL. If the URL is a data URI (`data:image/png;base64,...`), the base64 payload is extracted and stored separately.

After streaming completes, the returned `Message` has:
- `content_type` set to `Image`
- `image_url` set to the URL
- `base64_data` set to the extracted base64 (if it was a data URI)

To download non-data-URI images after streaming, use `send_with_image_download()` or call `download_image()` separately.
