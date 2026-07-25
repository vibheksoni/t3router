# CLI Guide

t3router includes an interactive terminal client binary called `t3chat` that provides a REPL interface to t3.chat.

## Installation

### From Source (Development)

```sh
cargo run --bin t3chat
```

### Release Build

```sh
cargo build --release --bin t3chat
./target/release/t3chat
```

### Docker

```sh
docker build -t t3chat .
```

Run with an `.env` file mounted:

```sh
docker run --rm -it \
    -v ~/.t3router:/root/.t3router \
    --env-file .env \
    t3chat
```

The `~/.t3router` volume mount preserves session state across container restarts.

## Environment Variables

All configuration is read from a `.env` file in the working directory (loaded via `dotenv`) or from the process environment.

| Variable | Required | Default | Description |
|---|---|---|---|
| `COOKIES` | Yes | — | Full cookie header from t3.chat browser DevTools |
| `CONVEX_SESSION_ID` | Yes | — | Convex session ID from t3.chat |
| `T3_MODEL` | No | `kimi-k2.5` | Default model for new conversations |
| `T3_SYSTEM_PROMPT` | No | (none) | System prompt injected into every request |
| `T3_TRACK_CREDITS` | No | `true` | Set to `false`/`0`/`no`/`off` to disable credit tracking |
| `T3_TIMEZONE` | No | `America/New_York` | Timezone sent in request userInfo |
| `T3_LOCALE` | No | `en-US` | Locale sent in request userInfo |

### Getting Cookies and Session ID

1. Open [t3.chat](https://t3.chat) in your browser and log in.
2. Open DevTools (F12) → Network tab.
3. Send any chat message.
4. Find the request to `https://t3.chat/api/chat`.
5. Copy the full `Cookie` header value into `COOKIES`.
6. Copy the `convexSessionId` value from the request body into `CONVEX_SESSION_ID`.

## REPL Commands

Type these commands at the `you>` prompt:

| Command | Description |
|---|---|
| `/help` | Show help menu with current model, system prompt, and credit tracking status |
| `/new` | Start a new conversation (clears messages and thread ID; system prompt remains active) |
| `/resume` | Resume the last saved session from `~/.t3router/session.json` |
| `/save` | Save the current session to `~/.t3router/session.json` |
| `/model` | Show the current model |
| `/model <name>` | Change the model (e.g. `/model claude-4-sonnet`) |
| `/credits` | Show current credit balance |
| `/quit` or `/exit` | Exit the REPL |

Any other input is sent as a message to the current model.

## Session Persistence

### Auto-Save

After every assistant response, the session is automatically saved to `~/.t3router/session.json`. This happens on a background thread to avoid blocking the REPL.

The saved session includes:
- Thread ID
- Current model name
- Full message history (with content type and image data)
- Timestamp of last update

### Resume on Startup

When the REPL starts, it checks for an existing session file. If found, it prompts:

```
Found a saved session. Resume? (Y/n):
```

Pressing Enter or typing `y`/`Y` resumes the session (restores thread ID, messages, and model). Typing `n` starts fresh.

### Manual Resume

Use `/resume` at any time to reload the saved session. This replaces the current conversation with the saved one.

### Manual Save

Use `/save` to explicitly persist the current session without waiting for the next message.

## Ctrl+C Handling

When Ctrl+C is pressed:

1. A background task listening for `SIGINT` sets a shutdown flag.
2. The main loop detects the flag on the next iteration.
3. The current session is saved to `~/.t3router/session.json`.
4. The REPL prints `Bye!` and exits cleanly.

If Ctrl+C is pressed while a response is streaming, the spinner is stopped and the session is saved after the current iteration completes.

## Credit Tracking

### How It Works

When credit tracking is enabled (`T3_TRACK_CREDITS=true`, the default):

1. Before sending a message, the REPL fetches the current balance.
2. The message is sent with streaming.
3. After the response completes, the balance is polled (up to 8 times, 200 ms apart) to detect the deduction.
4. The deducted amount is displayed inline after the response:

```
assistant> Here is your answer...
(0.0234 credits)
```

### Disabling Credit Tracking

Set `T3_TRACK_CREDITS=false` in your `.env` file to skip all balance API calls. This reduces latency by eliminating the pre-request balance fetch and post-request polling. The `/credits` command still works independently.

## Streaming Output

### Spinner

While waiting for the first token from the model, a braille spinner animation is displayed:

```
assistant> ⠋ thinking...
```

The spinner cycles through 10 frames at 80 ms intervals.

### Token-by-Token Display

When the first text delta arrives, the spinner is replaced with `assistant> ` and subsequent tokens are printed as they arrive:

```
assistant> Here is a detailed explanation of...
```

### Image Responses

If the model returns an image, the URL is displayed:

```
assistant> [image] https://t3.chat/generated/image.png
```

### Error Handling

If a request fails, the spinner line is cleared and the error is printed:

```
Error: failed to connect to t3.chat
```
