# Contributing

Thanks for your interest in improving Coontext.

## Development setup

```bash
git clone https://github.com/coontext/coontext
cd coontext
cargo build
cargo test
cargo run
```

The first build is slow (5–15 minutes) because of `wgpu`, `iced`, `syntect`
and friends. Subsequent builds are fast thanks to incremental compilation.

If you want to iterate faster, use `cargo check` instead of `cargo build`
during development — it skips linking.

## Code style

- `cargo fmt` before committing.
- `cargo clippy --all-targets -- -D warnings` must be clean.
- No `.unwrap()` or `.expect()` in non-test code — convert errors into
  `Message` variants and display them as toasts.

## Running the test suite

```bash
cargo test
```

All tests live in `#[cfg(test)]` modules alongside their implementations.

## Architecture notes

See the **Architecture** section of the [README](./README.md) for the layout.
A few things that tripped up the original author and may trip up you too:

1. **Iced 0.13 uses the builder API**, not the trait-based `Application`
   pattern you may have seen in earlier releases. Look at `src/main.rs` for
   the canonical initialization.
2. **The text buffer uses char indices**, not byte indices, in its public API.
   Byte conversion happens only at ropey boundaries. Doing it the other way
   gets you into multi-byte UTF-8 trouble immediately.
3. **Service channels must be bridged into iced via `stream::channel` +
   `run_with_id`.** Regular tokio channels don't integrate directly with iced's
   subscription runtime. See `src/app/subscription.rs`.
4. **`tray-icon` is not `Send`** on macOS because it uses `Rc<RefCell<...>>`
   internally. We `Box::leak` it so it lives for the process lifetime without
   being stored in a mutex.

## Filing issues

When filing a bug, please include:

- Your OS and version (`sw_vers` on macOS, `lsb_release -a` on Linux).
- `rustc --version`.
- Whether you're running a debug or release build.
- Exact reproduction steps.

## Adding features

Coontext is small enough that new features usually touch three or four files.
The typical path for adding a feature:

1. Add any new data to `src/core/` or `src/app/state.rs`.
2. Add new `Message` variants in `src/app/message.rs`.
3. Handle them in `Coontext::update` in `src/app/mod.rs`.
4. Update the relevant view in `src/views/` or widget in `src/widgets/`.
5. Write a test in the nearest `#[cfg(test)]` module.

## License

By contributing you agree to license your contributions under the MIT license.
