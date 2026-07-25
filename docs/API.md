# API Reference

Complete reference for all public types and methods in t3router.

## Client

The main entry point for interacting with t3.chat.

```rust
use t3router::t3::client::Client;
use t3router::t3::config::Config;
use t3router::t3::message::{Message, Type};

let mut client = Client::new(cookies, convex_session_id);
client.init().await?;
```

### Methods

#### `new(cookies: String, convex_session_id: String) -> Self`

Creates a new `Client` with the given cookie header and Convex session ID. Internally builds an `wreq::Client` with Chrome136 TLS emulation and an enabled cookie store. Also creates a `UsageClient` sharing the same cookies.

#### `warmup(&mut self) -> Result<bool, wreq::Error>`

Refreshes the session by calling the active sessions endpoint to update cookies. Skips the homepage warm-up, making it faster than `init()`. Returns `true` if the refresh succeeded.

#### `init(&self) -> Result<bool, wreq::Error>`

Sends a GET request to `https://t3.chat/` to warm up cookies and establish a session. Returns `true` if the request succeeded.

#### `refresh_session(&mut self) -> Result<bool, wreq::Error>`

Calls the `auth.getActiveSessions` tRPC endpoint. If the response contains an `x-workos-session` header, updates the client's cookies by replacing any existing `wos-session` value with the new one. Also updates the internal `UsageClient` cookies. Returns `true` if the request succeeded.

#### `send(&mut self, model: &str, new_message: Option<Message>, config: Option<Config>) -> Result<Message, wreq::Error>`

Sends the current conversation to the chat API and returns the assistant's response. If `new_message` is provided, it is appended to the message history before sending. If no messages exist, returns a placeholder error message. Generates a new thread ID (UUID v4) if none is set. The response is parsed from the SSE stream into a `Message`.

#### `send_stream<F>(&mut self, model: &str, new_message: Option<Message>, config: Option<Config>, on_text_delta: F) -> Result<Message, wreq::Error> where F: FnMut(&str)`

Same as `send()` but streams text deltas as they arrive. The `on_text_delta` callback is invoked for each text chunk during streaming. The full response is still accumulated and returned as a `Message`.

#### `send_with_credits(&mut self, model: &str, new_message: Option<Message>, config: Option<Config>) -> Result<ChatResponse, Box<dyn std::error::Error>>`

Sends a message and tracks credit deduction. Fetches balance before the request, sends the message, then polls for the balance change. Returns a `ChatResponse` with credit fields populated. If `config.track_credits` is `false`, skips all balance calls and returns `None` for credit fields.

#### `send_with_credits_stream<F>(&mut self, model: &str, new_message: Option<Message>, config: Option<Config>, on_text_delta: F) -> Result<ChatResponse, Box<dyn std::error::Error>> where F: FnMut(&str)`

Combines streaming output with credit tracking. Fetches balance before streaming, streams text deltas via callback, then polls for credit deduction after the stream completes.

#### `send_with_image_download(&mut self, model: &str, new_message: Option<Message>, config: Option<Config>, save_path: Option<&Path>) -> Result<Message, Box<dyn std::error::Error>>`

Sends a message and, if the response contains an image, downloads it. If `save_path` is provided, saves the image to that path. The downloaded image is base64-encoded and stored in the returned `Message`'s `base64_data` field. Also updates the last message in the client's history.

#### `new_conversation(&mut self)`

Resets the thread ID to `None` and clears all messages. The next send will generate a new thread ID.

#### `resume_conversation(&mut self, thread_id: String, messages: Vec<Message>)`

Sets the thread ID and message history to resume a previous conversation. Clears the last finish reason.

#### `append_message(&mut self, message: Message)`

Appends a message to the conversation history without sending it.

#### `get_messages(&self) -> &Vec<Message>`

Returns a reference to the current message history.

#### `clear_messages(&mut self)`

Clears all messages from the conversation history. Does not reset the thread ID.

#### `get_thread_id(&self) -> Option<&String>`

Returns the current thread ID if one has been set (either by `resume_conversation` or after a successful send).

#### `download_image(&self, url: &str, save_path: Option<&Path>) -> Result<String, Box<dyn std::error::Error>>`

Downloads an image from a URL. If `save_path` is provided, saves the file to disk (creating parent directories as needed). Returns the base64-encoded image data.

#### `finalize_credits(&mut self, credits_before: Option<f64>) -> (Option<f64>, Option<f64>)`

Polls for credit deduction after a streamed response. Returns `(credits_after, credits_deducted)`. Updates `cached_balance`.

### Fields

- `usage_client: UsageClient` — public field for direct credit/balance queries.
- `cached_balance: Option<f64>` — last known balance, updated after credit tracking calls.

## ChatResponse

Returned by `send_with_credits` and `send_with_credits_stream`.

| Field | Type | Description |
|---|---|---|
| `message` | `Message` | The assistant's response message |
| `thread_id` | `String` | The thread ID used for this request |
| `model` | `String` | The model name used for this request |
| `credits_before` | `Option<f64>` | Balance before the request (None if tracking disabled) |
| `credits_after` | `Option<f64>` | Balance after the request |
| `credits_deducted` | `Option<f64>` | Credits consumed by this request |
| `finish_reason` | `Option<String>` | Finish reason from the SSE stream (e.g. "stop") |

## Config

Request configuration. Controls search, reasoning, system prompt, and credit tracking behavior.

```rust
use t3router::t3::config::{Config, ReasoningEffort};

let config = Config {
    include_search: true,
    reasoning_effort: ReasoningEffort::High,
    system_prompt: Some("You are a helpful assistant.".to_string()),
    timezone: "America/New_York".to_string(),
    locale: "en-US".to_string(),
    track_credits: true,
};
```

### Fields

| Field | Type | Default | Description |
|---|---|---|---|
| `include_search` | `bool` | `false` | Enable web search in responses |
| `reasoning_effort` | `ReasoningEffort` | `Low` | Reasoning depth for the model |
| `system_prompt` | `Option<String>` | `None` | System prompt injected into preferences |
| `timezone` | `String` | `"America/New_York"` | Timezone sent in userInfo |
| `locale` | `String` | `"en-US"` | Locale sent in userInfo |
| `track_credits` | `bool` | `true` | When false, skip all balance API calls |

### `Config::new() -> Config`

Returns a config with all defaults.

### `Config::from_env() -> Config`

Reads configuration from environment variables:

| Variable | Field | Mapping |
|---|---|---|
| `T3_SYSTEM_PROMPT` | `system_prompt` | Empty string → `None` |
| `T3_TIMEZONE` | `timezone` | Defaults to `America/New_York` |
| `T3_LOCALE` | `locale` | Defaults to `en-US` |
| `T3_TRACK_CREDITS` | `track_credits` | `0`, `false`, `no`, `off` (case-insensitive) → `false`; otherwise `true` |

`include_search` and `reasoning_effort` are not read from env and use defaults.

## ReasoningEffort

```rust
pub enum ReasoningEffort {
    Low,
    Medium,
    High,
}
```

### `as_str(&self) -> &'static str`

Returns the string representation: `"low"`, `"medium"`, or `"high"`.

## Message

Represents a single message in a conversation.

```rust
use t3router::t3::message::{Message, Type, ContentType};
```

### Fields

| Field | Type | Description |
|---|---|---|
| `id` | `String` | UUID v4 identifier |
| `role` | `Type` | `User` or `Assistant` |
| `content` | `String` | Text content or image URL |
| `content_type` | `ContentType` | `Text` or `Image` |
| `image_url` | `Option<String>` | URL for image messages |
| `base64_data` | `Option<String>` | Base64-encoded image data |

### Constructors

#### `Message::new(role: Type, content: String) -> Self`

Creates a text message with a random UUID.

#### `Message::new_image(role: Type, url: String, base64: Option<String>) -> Self`

Creates an image message. Sets `content` to the URL, `content_type` to `Image`, and `image_url` to the URL.

#### `Message::with_id(id: String, role: Type, content: String) -> Self`

Creates a text message with a specific ID (for restoring saved sessions).

## SavedSession

Serializable conversation state for persistence.

```rust
use t3router::t3::session::SavedSession;
```

### Fields

| Field | Type | Description |
|---|---|---|
| `thread_id` | `String` | Thread identifier |
| `model` | `String` | Model used for the session |
| `messages` | `Vec<SavedMessage>` | Serialized messages |
| `updated_at` | `i64` | Unix timestamp of last update |

### Methods

#### `SavedSession::from_client(thread_id: &str, model: &str, messages: &[Message]) -> Self`

Builds a `SavedSession` from live client state. Maps `Type::User` → `"user"`, `Type::Assistant` → `"assistant"`, and `ContentType::Text` → `"text"`, `ContentType::Image` → `"image"`.

#### `into_messages(&self) -> Vec<Message>`

Reconstructs `Message` objects from persisted data. Image messages (`content_type == "image"`) are created via `Message::new_image`; text messages via `Message::new`.

## SavedMessage

Serialized form of a single message.

| Field | Type | Serde Attribute | Description |
|---|---|---|---|
| `role` | `String` | — | `"user"` or `"assistant"` |
| `content` | `String` | — | Text content or image URL |
| `content_type` | `String` | `#[serde(default)]` | `"text"` or `"image"` |
| `image_url` | `Option<String>` | `#[serde(default)]` | Image URL if image message |
| `base64_data` | `Option<String>` | `#[serde(default)]` | Base64 image data if available |

The `#[serde(default)]` attributes ensure backward compatibility with session files created before image support was added.

## Session Functions

### `default_session_path() -> PathBuf`

Returns `~/.t3router/session.json`. Falls back to `./.t3router/session.json` if the home directory cannot be determined.

### `save_session(session: &SavedSession) -> Result<(), Box<dyn std::error::Error>>`

Serializes the session as pretty-printed JSON and writes it to `default_session_path()`. Creates the `.t3router` directory if it does not exist.

### `load_session() -> Result<Option<SavedSession>, Box<dyn std::error::Error>>`

Reads and deserializes the session from `default_session_path()`. Returns `Ok(None)` if no session file exists.

## UsageClient

Queries t3.chat's tRPC API for credit, subscription, and session data.

```rust
use t3router::t3::usage::UsageClient;

let usage = UsageClient::new(cookies);
let balance = usage.get_balance().await?;
```

### Methods

#### `new(cookies: String) -> Self`

Creates a `UsageClient` with Chrome136 TLS emulation and cookie store.

#### `set_cookies(&mut self, cookies: String)`

Updates the cookie header (used by `Client::refresh_session` when cookies are rotated).

#### `get_customer_data(&self) -> Result<CustomerData, Box<dyn std::error::Error>>`

Fetches full customer data from the `getCustomerData` tRPC endpoint. Returns balance, usage percentages, subscription info, and billing reset timestamps.

#### `get_pricing_products(&self) -> Result<Vec<PricingProduct>, Box<dyn std::error::Error>>`

Fetches available pricing products from the `getPricingProducts` tRPC endpoint.

#### `get_subscription_data(&self) -> Result<SubscriptionData, Box<dyn std::error::Error>>`

Fetches subscription status (paid/free, tier) from the `getSubscriptionData` tRPC endpoint.

#### `get_active_sessions(&self) -> Result<Vec<SessionInfo>, Box<dyn std::error::Error>>`

Fetches active sessions from the `auth.getActiveSessions` tRPC endpoint.

#### `get_balance(&self) -> Result<f64, Box<dyn std::error::Error>>`

Convenience method that calls `get_customer_data` and extracts the `balance` field.

### CustomerData

| Field | Type |
|---|---|
| `sub_tier` | `String` |
| `balance` | `f64` |
| `lifetime_balance` | `f64` |
| `is_balance_reliable` | `bool` |
| `usage_band` | `String` |
| `billing_provider` | `String` |
| `usage_four_hour_percentage` | `f64` |
| `usage_month_percentage` | `f64` |
| `usage_period_percentage` | `f64` |
| `billing_next_reset_at` | `Option<i64>` |
| `usage_four_hour_next_reset_at` | `Option<i64>` |
| `usage_month_next_reset_at` | `Option<i64>` |
| `usage_window_next_reset_at` | `Option<i64>` |
| `subscription` | `Option<Subscription>` |

### Subscription

| Field | Type |
|---|---|
| `product_id` | `String` |
| `product_name` | `String` |
| `status` | `String` |
| `current_period_start` | `Option<i64>` |
| `current_period_end` | `Option<i64>` |
| `canceled_at` | `Option<i64>` |
| `trial_ends_at` | `Option<i64>` |

### PricingProduct

| Field | Type |
|---|---|
| `id` | `String` |
| `name` | `String` |
| `is_add_on` | `bool` |
| `scenario` | `String` |
| `is_free` | `bool` |

### SubscriptionData

| Field | Type |
|---|---|
| `is_paid` | `bool` |
| `sub_tier` | `String` |

### SessionInfo

| Field | Type |
|---|---|
| `session_id` | `String` |
| `created_at` | `Option<i64>` |
| `expires_at` | `Option<i64>` |
| `ip_address` | `String` |
| `user_agent` | `String` |

## ModelsClient

Fetches model metadata from t3.chat.

```rust
use t3router::t3::models::ModelsClient;

let models_client = ModelsClient::new(cookies, convex_session_id);
let models = models_client.get_models().await?;
```

### Methods

#### `new(cookies: String, convex_session_id: String) -> Self`

Creates a `ModelsClient` with Chrome136 TLS emulation.

#### `get_models(&self) -> Result<Vec<ModelInfo>, Box<dyn std::error::Error>>`

Fetches all models with full metadata by scraping JavaScript chunks from the t3.chat homepage. Parses model definitions from minified JS using regex. Returns models sorted by ID with duplicates removed.

#### `get_model_statuses(&self) -> Result<Vec<ModelStatus>, Box<dyn std::error::Error>>`

Returns model statuses. Tries dynamic fetching first; falls back to a hardcoded list of known models if fetching fails.

#### `get_model_statuses_trpc(&self) -> Result<Vec<ModelStatus>, Box<dyn std::error::Error>>`

Fetches real-time model statuses from the `getModelStatuses` tRPC endpoint. Falls back to `get_model_statuses()` if the tRPC response is empty.

#### `get_model_benchmarks(&self) -> Result<Vec<ModelBenchmark>, Box<dyn std::error::Error>>`

Fetches model benchmark scores from the `getAllModelBenchmarks` tRPC endpoint.

### ModelInfo

| Field | Type |
|---|---|
| `id` | `String` |
| `name` | `String` |
| `provider` | `String` |
| `developer` | `String` |
| `short_description` | `String` |
| `full_description` | `String` |
| `requires_pro` | `bool` |
| `premium` | `bool` |
| `disabled` | `bool` |
| `legacy` | `bool` |
| `aa_identifier` | `Option<String>` |
| `cost` | `ModelCost` |
| `credit_amount` | `Option<i64>` |
| `limits` | `ModelLimits` |
| `features` | `Vec<String>` |
| `search_tags` | `Vec<String>` |
| `api_key_support` | `String` |
| `added_on` | `Option<String>` |
| `knowledge_cutoff_date` | `Option<String>` |
| `retired_on` | `Option<String>` |
| `succeded_by` | `Option<String>` |

### ModelCost

| Field | Type |
|---|---|
| `input` | `Option<f64>` |
| `output` | `Option<f64>` |
| `cache_read` | `Option<f64>` |
| `cache_write` | `Option<f64>` |
| `fixed` | `Option<f64>` |

### ModelLimits

| Field | Type |
|---|---|
| `app_max_input_tokens` | `Option<i64>` |
| `app_max_output_tokens` | `Option<i64>` |
| `provider_max_input_tokens` | `Option<i64>` |
| `provider_max_output_tokens` | `Option<i64>` |

### ModelStatus

| Field | Type |
|---|---|
| `name` | `String` |
| `indicator` | `String` |
| `description` | `String` |

### ModelBenchmark

| Field | Type |
|---|---|
| `model_id` | `String` |
| `benchmark_id` | `String` |
| `score` | `f64` |
| `description` | `String` |

## HistoryClient

Parses conversation history from browser sessionStorage data.

```rust
use t3router::t3::history::HistoryClient;

let history = HistoryClient::new(cookies, convex_session_id);
let threads = history.parse_ephemeral_threads(&storage_json);
```

### Methods

#### `new(cookies: String, convex_session_id: String) -> Self`

Creates a `HistoryClient`. Cookies are stored for future Convex WebSocket support.

#### `parse_ephemeral_threads(&self, storage_json: &str) -> Vec<Thread>`

Parses ephemeral threads from sessionStorage `ephemeral-chat-data` JSON. Extracts threads from the `state.threads` array.

#### `parse_ephemeral_messages(&self, storage_json: &str, thread_id: &str) -> Vec<ThreadMessage>`

Parses messages for a specific ephemeral thread from the `state.messages[threadId]` array.

#### `parse_sidebar_threads(&self, storage_json: &str) -> Vec<Thread>`

Parses threads from sidebar thread list cache (sessionStorage keys matching `sidebar-thread-list:*`).

### Thread

| Field | Type |
|---|---|
| `id` | `String` |
| `title` | `String` |
| `model` | `String` |
| `profile_id` | `String` |
| `created_at` | `f64` |
| `updated_at` | `f64` |
| `last_message_at` | `f64` |
| `generation_status` | `String` |
| `is_ephemeral` | `bool` |

### ThreadMessage

| Field | Type |
|---|---|
| `id` | `String` |
| `thread_id` | `String` |
| `role` | `String` |
| `content` | `String` |
| `model` | `String` |
| `created_at` | `f64` |
| `error` | `Option<String>` |

## poll_credit_delta

```rust
pub(crate) async fn poll_credit_delta(
    usage_client: &UsageClient,
    credits_before: Option<f64>,
) -> (Option<f64>, Option<f64>)
```

> **Visibility**: `pub(crate)` — accessible within the crate but not exported to external consumers. Used internally by `send_with_credits`, `send_with_credits_stream`, and the REPL.

Polls the balance endpoint up to 8 times with 200 ms intervals to detect credit deduction. Returns `(credits_after, credits_deducted)`.

- If a deduction greater than 0.0001 is detected, returns immediately.
- After 8 attempts with no detected delta, performs a final fetch and computes the difference.
- If `credits_before` is `None`, all deltas will be `None`.
