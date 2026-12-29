# Review rules

These rules go on top of the default rules of dev-team:review. A row with the same category name as a default row replaces it. Each severity is an upper limit.

| Category | What counts | Severity |
| :--- | :--- | :--- |
| Commit | The title is not in English, not in the imperative mood, or longer than 72 characters; or the message is too vague to tell what changed. This replaces the default `Commit` row: titles here do not use the conventional `type(scope): subject` format | WARN |
| Public repo | The change adds a company's name, logo, data, e-mail address or internal path, or a real image, anywhere: code, comments, tests, docs or commit messages. Names of public tools and services the repo uses, and commit co-author trailers, do not count | BUG |
| Direct `gpui` dependency | A `Cargo.toml` lists `gpui` itself instead of going through `gpui-kit` | BUG |
| UI test level | A UI test checks something a unit test can already see | WARN |
| Speed tests | A test measures time or asserts a time limit, or a benchmark is added | WARN |
