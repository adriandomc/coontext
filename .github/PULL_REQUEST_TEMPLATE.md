<!--
Thanks for contributing to Coontext! Please fill in the sections below.
Delete anything that doesn't apply to your change.
-->

## Summary

<!-- What does this PR do, and why? One or two short paragraphs. -->

## Linked issues

<!-- Use `Closes #123` to auto-close the issue when the PR merges. -->

Closes #

## Testing performed

- [ ] Unit tests added or updated
- [ ] Manual testing on macOS
- [ ] Manual testing on Linux
- [ ] Manual testing on Windows

<!--
Describe what you actually tested, not just which boxes you ticked. For
example: "Opened a project with 50 notes, captured 10 screenshots in a
row, renamed two files, restarted the app, verified state was preserved."
-->

## Screenshots or recordings

<!--
For any UI change, include a before/after screenshot or a short recording.
Drag and drop images directly into this text box.
-->

## Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --all-targets -- -D warnings` passes
- [ ] `cargo test --all` passes
- [ ] `CHANGELOG.md` `[Unreleased]` section updated (if the change is
      user-visible or affects behavior)
- [ ] User-facing docs updated (`README.md`, `docs/`, in-app strings) if
      this changes anything a user interacts with
- [ ] No new runtime dependencies added, or if added, justified in the
      summary above
