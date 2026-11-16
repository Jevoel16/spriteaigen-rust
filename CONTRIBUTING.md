# Contributing

Read the [LICENSE](LICENSE) first: this project is source-available, not open source, and contributions fall under its section 6.

## Branches and commits
- Branch from `main` with a prefix: `feat/short-description` or `fix/short-description`.
- Use Conventional Commits, for example `feat: add palette swap command` or `fix: keep frame names on save`.
- Versions follow SemVer and are bumped per release, not per commit.

## Before opening a pull request
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- New logic comes with a test.
- Update the README with every change that affects how the tool is used.
- Ask in an issue before adding a crate.
