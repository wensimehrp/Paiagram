# Paiagram-Log

Notification displaying and logging crate for Paiagram. This crate provides the [`Logger`] and 
[`Notification`] structs to handle the following simultaneously:

- Showing a notification in the UI
- Logging to the console

Use the following syntax to display a notification in the UI and log the message:

```rust
use log::info;

info!(ui = true; "Your usual logging string");
```

See <https://docs.rs/log/0.4.35/log/kv/> for more information on structured logging.
