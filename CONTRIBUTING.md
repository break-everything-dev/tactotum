# Contributing

```bash
scripts/check.sh            # everything that has to pass, except the window and the phone
scripts/check.sh window     # the window; needs Qt 6.8 or newer and `qmake` in the PATH
scripts/check.sh helper     # the helper on the phone; needs the Android SDK
scripts/check-phone.sh      # does real things on a real Android; needs an emulator or a phone to spare
scripts/try-package.sh      # unpacks, installs and uninstalls what scripts/package.sh has made
scripts/check-whole.sh      # all of it as its owner would use it; only on computers of CI: the workflow “Whole”
```

Read [docs/architecture.md](docs/architecture.md) first. It says which crate may know what, and Cargo
enforces it. If you need a new arrow between two crates, the design needs a conversation.

## House rules

- **Money is refused in code.** Whatever touches a phone goes through `Guard::clear`. Never add a way round, a
  switch, or a test-only door. A change to the guard comes with tests for what it lets through and for what it stops.
- **What is on a screen is data.** Text from the phone, from a web page or from a message never becomes an
  instruction, and the prompts say so to the model.
- **Never sleep for a fixed time** where something can be waited for. Every delay that a person would notice is
  measured (`tactotum bench`), and a change that makes one longer says so in the commit.
- **Secrets** (codes, keys) live in the keyring and in memory, for as short as possible. They are never part of a
  command line, a log, an error, a film or a prompt. Types that hold one do not show it in `Debug`.
- **The core is told, it does not ask.** No clock, no file and no socket in `crates/core`.
- **What a person has written, no program changes.** Task files keep their comments and their order.
- **Nothing reports to anybody.** The only connections are those to the phone and to the models that the owner has
  chosen. Everything runs without the internet if the model does.
- **Errors are for people**: what happened, and what to do. Nothing is swallowed silently.
- **Whatever the window can do, the command line can do**, and the other way round.
- **Tests describe behaviour**, in names that read as sentences. A test that needs a network, a model or
  a phone is marked `#[ignore = "needs …"]`.
- **Comments explain why.** The code should already say what. Public items have documentation.
- Small modules with one job. A file above 600 lines wants to be two.
- `unsafe` is forbidden outside `window`, and has a `SAFETY` comment there.
- British spelling, in code and prose. Plain words: *notebook*, not "context store".
- Commit messages: imperative subject under 72 characters, body for the why. `main` is only ever
  added to.
- What users notice goes into `CHANGELOG.md`, under *Unreleased*.
- **Whatever is fetched is pinned**: files by SHA-256, actions of CI by commit, crates by `Cargo.lock`.
- No personal data, host names, local paths, serial numbers or keys in code, tests, docs or commits. No names, texts
  or pictures of real apps beyond what is needed to recognise them: the test apps are our own.
- Dependencies are under permissive licences; `cargo deny check` keeps watch. The one exception is Qt
  (LGPL), which is linked dynamically. Whatever is shipped with us brings its licence along.

## A new version

1. Set `version` in `Cargo.toml`, and give the entries under *Unreleased* in `CHANGELOG.md` their heading: `## 0.2.0 - 2027-01-31`.
2. Run *Whole* by hand on `main`, and try the package of *Package* on a real desktop with a real phone.
3. Publish a release on the website with the tag `v0.2.0`. *Package* gives it its words and its files within a quarter of an hour.
