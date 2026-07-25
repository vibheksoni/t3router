# Architecture

t3router is a Rust client library for [t3.chat](https://t3.chat) that provides access to 50+ AI models via cookie-based authentication with TLS impersonation. This document covers the internal architecture, module responsibilities, and key design patterns.

## Module Structure

All library code lives under `src/t3/`, re-exported from the crate root via `src/lib.rs`.

### `client.rs` — Core Client and SSE Pipeline

The central module. Contains:

- **`Client`** struct — holds cookies, Convex session ID, thread state, message history, an `wreq::Client` with Chrome136 TLS emulation, and a `UsageClient` for credit tracking.
- **`SseAccumulator`** — internal struct that buffers and parses Server-Sent Events from the streaming chat endpoint.
- **`ChatResponse`** — returned by credit-tracking send methods; wraps the assistant `Message` with thread ID, model name, credit deltas, and finish reason.
- **`poll_credit_delta`** — free function that polls the balance endpoint up to 8 times (200 ms apart) to detect credit deduction after a request.

The client builds JSON request bodies matching t3.chat's internal schema (messages array, thread metadata, model params, user configuration, preferences) and POSTs to `https://t3.chat/api/chat`.

### `config.rs` — Request Configuration

Defines `Config` and `ReasoningEffort`. `Config::new()` returns defaults; `Config::from_env()` reads environment variables for system prompt, timezone, locale, and credit tracking toggle.

### `message.rs` — Message Model

Defines `Message`, `Type` (User/Assistant), and `ContentType` (Text/Image). Provides three constructors: `new` (text, random UUID), `new_image` (image URL + optional base64), and `with_id` (text with explicit ID).

### `models.rs` — Model Discovery

`ModelsClient` fetches model metadata by scraping JavaScript chunks linked from the t3.chat homepage. It uses regex to parse model definitions from minified JS (backtick-delimited strings, `new Set([...])` patterns). Also queries tRPC endpoints for real-time model statuses and benchmarks.

### `session.rs` — Session Persistence

Defines `SavedSession` and `SavedMessage` for serializing conversation state to `~/.t3router/session.json`. Uses `#[serde(default)]` on optional fields for backward compatibility with older session files. Provides `save_session()`, `load_session()`, and `default_session_path()`.

### `usage.rs` — Credit and Subscription Tracking

`UsageClient` queries t3.chat's tRPC API for customer data (balance, usage percentages, subscription info), pricing products, subscription status, and active sessions. Handles multiple tRPC response formats (JSONL, JSON, nested transformer arrays) via `extract_trpc_result`.

### `history.rs` — Browser Storage Parsing

`HistoryClient` parses conversation history from browser sessionStorage data (ephemeral threads, sidebar thread lists). t3.chat stores thread history client-side; this module provides offline parsing of exported storage data.

### `repl.rs` — Interactive Terminal

Implements the interactive REPL loop for the `t3chat` binary. Handles slash commands, streaming output with spinner, automatic session save/resume, and Ctrl+C graceful shutdown.

## SseAccumulator Design

The `SseAccumulator` is the core of the streaming pipeline. It solves three problems:

### SSE Line Buffering

SSE protocol is line-based — each event is a `data: <json>\n` line. However, TCP chunks do not respect line boundaries. A single chunk may contain partial lines, multiple lines, or span across chunks.

`SseAccumulator` maintains a `line_buffer: String`. When `push_chunk` is called:

1. The incoming chunk bytes are appended to `line_buffer`.
2. The buffer is scanned for `\n` characters.
3. Each complete line is extracted, trimmed, and passed to `process_line`.
4. Incomplete trailing data remains in the buffer for the next chunk.

After the stream ends, `finish()` processes any remaining buffered content.

### Event Type Handling

`process_line` parses each `data: ` prefixed line as JSON and dispatches by `type`:

| SSE Event Type | Action |
|---|---|
| `text-delta` / `text` | Extracts delta text, appends to `text_result`, invokes `on_text_delta` callback |
| `image-gen` | Extracts image URL from `url`, `content`, or `delta.url` fields; captures inline base64 if data URI |
| `tool-output-available` / `tool-output-partially-available` | Extracts image URL from nested `output` objects or arrays |
| `finish` / `step-finish` | Records `finishReason` or `finish_reason` |

### Text Delta Extraction

`extract_text_delta` handles multiple JSON shapes:
- `delta` as string
- `delta.text` as nested object
- `text` as top-level string
- `content` as array of `{text: "..."}` objects

### Image Handling

When an image URL is a `data:image/...;base64,...` URI, `capture_inline_base64` splits and stores the base64 portion separately. This allows the client to return both the URL and the raw image data.

### Result Finalization

`into_result()` returns `(text, image_url, inline_base64)`. Returns an error if both text and image are empty (no valid content).

## Streaming Pipeline

The streaming path in `send_stream()`:

```
Client::send_stream()
  → prepare_send()           // append message, resolve thread_id + config
  → build_chat_body()        // construct t3.chat JSON payload
  → post_chat()              // POST to /api/chat
  → response.bytes_stream()  // wreq streaming body
  → loop:
      stream.next() → chunk bytes
      SseAccumulator::push_chunk(chunk_str, &mut on_text_delta)
  → SseAccumulator::finish()  // flush remaining buffer
  → finalize_from_accumulator()  // build Message, push to history, set thread_id
```

The non-streaming `send()` path reads the full response body as text, then processes line-by-line through `SseAccumulator` with a no-op callback.

## Credit Tracking Flow

Credit tracking compares the account balance before and after a chat request:

1. **Before send**: `UsageClient::get_balance()` fetches current balance via tRPC `getCustomerData` endpoint. Stored in `credits_before` and `client.cached_balance`.
2. **Send message**: The chat request completes normally.
3. **Poll for delta**: `poll_credit_delta()` is called with `credits_before`:
   - Loops up to **8 attempts**
   - Each attempt calls `get_balance()` and compares to `credits_before`
   - If `|delta| > 0.0001`, returns immediately with the detected deduction
   - Between attempts, sleeps **200 ms** (skipped on the last attempt)
   - If no delta detected after 8 attempts, does a final balance fetch and computes the difference
4. **Result**: Returns `(credits_after, credits_deducted)` as `Option<f64>`.

When `Config::track_credits` is `false`, all balance API calls are skipped and credit fields are `None`.

## Session Persistence

### Serialization Format

`SavedSession` serializes to JSON:

```json
{
  "thread_id": "uuid-string",
  "model": "kimi-k2.5",
  "messages": [
    {
      "role": "user",
      "content": "Hello",
      "content_type": "text",
      "image_url": null,
      "base64_data": null
    }
  ],
  "updated_at": 1753324800
}
```

### Backward Compatibility

`SavedMessage` uses `#[serde(default)]` on `content_type`, `image_url`, and `base64_data`. This means session files saved by older versions of the library (before image support) can still be loaded — missing fields default to `"text"`, `None`, and `None` respectively.

### Storage Location

`default_session_path()` returns `~/.t3router/session.json`. The `.t3router` directory is created automatically by `save_session()` if it does not exist.

### Conversion

- `SavedSession::from_client(thread_id, model, &messages)` — builds a `SavedSession` from live `Message` objects, mapping `Type` enum to string and `ContentType` enum to string.
- `SavedSession::into_messages()` — reconstructs `Vec<Message>` from persisted data, restoring image messages with their URLs and base64 data.

## TLS Impersonation

t3.chat uses TLS fingerprinting to detect non-browser clients. t3router uses the `wreq` HTTP client with `wreq_util::Emulation::Chrome136` to emulate Chrome 136's TLS handshake (JA3/JA4 fingerprint, HTTP/2 settings, cipher suite ordering).

```rust
wreq::Client::builder()
    .emulation(Emulation::Chrome136)
    .cookie_store(true)
    .build()
```

Both `Client` and `UsageClient` construct their own `wreq::Client` instances with this configuration. The cookie store is enabled for automatic session cookie management.

## tRPC API Interaction Patterns

t3.chat uses [tRPC](https://trpc.io) for its API layer. Responses come in multiple formats depending on the endpoint and headers:

### JSONL Format

When `trpc-accept: application/jsonl` is sent, the response body is newline-delimited JSON. Each line is a separate tRPC response envelope:

```json
{"result":{"data":{"json":{...}}}}
```

### JSON Format

Standard tRPC batch responses return a JSON array of result envelopes.

### Nested Transformer Format

Some responses use tRPC's [SuperJSON](https://github.com/blitz-js/superjson) transformer, producing nested arrays:

```json
[{"json": {...}}, {"json": {...}}, [{"json": {...}}]]
```

The `extract_trpc_result` function in `usage.rs` handles all three formats by:
1. Attempting to parse the full body as JSON
2. Falling back to line-by-line JSONL parsing
3. Collecting candidates from `result.data.json` paths and nested array structures
4. Selecting the best candidate by checking for known field signatures (`subTier`, `isPaid`, `sessionId`, `balance`, `id`)
