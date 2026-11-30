# Testing your app

A window app's logic is ordinary Rust, and its handlers are ordinary methods, so both can be tested with `cargo test`. **Build › Test** (<kbd>⇧⌘T</kbd>) runs every test, and the **Test Explorer** runs one at a time.

## Testing logic

Keep what the app works out in plain functions, and test those:

```rust
fn count_words(text: &str, ignore_numbers: bool) -> usize {
    text.split_whitespace()
        .filter(|w| !ignore_numbers || !w.chars().all(|c| c.is_ascii_digit()))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(count_words("one two  three", false), 3);
        assert_eq!(count_words("call 555 now", true), 2);
    }
}
```

## Testing a window

Slint's testing backend makes a window without showing it, so a test can set properties, call handlers and check what the window would show. Add it as a dev-dependency:

```toml
[dev-dependencies]
i-slint-backend-testing = "=1.19.0"
```

Then, in a test, start it, make the window, and use it as a person would. `invoke_<callback>` calls a callback the way the window would, so the test goes through your handler; a test can also call a handler method directly:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:tests}}
```

Every template comes with tests like these; the [word-counter example](../../../examples/word-counter) has both kinds.

## Message boxes in tests

A message box waits for an answer, so a test that reaches one would wait for ever. Keep them at the edges of handlers (decide first, then ask), so the deciding code can be tested on its own.

## Pictures of the window

`PEROX_SNAPSHOT=out.png cargo run` saves a picture of the first window and quits: useful to check a layout in CI. See [snapshot](../api/snapshot.md).
