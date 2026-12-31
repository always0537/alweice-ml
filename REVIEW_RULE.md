# Review rules

These rules go on top of the default rules of dev-team:review. A row with the same category name as a default row replaces it. Each severity is an upper limit.

| Category | What counts | Severity |
| :--- | :--- | :--- |
| Commit | The title is not in English, not in the imperative mood, or longer than 72 characters; or the message is too vague to tell what changed. This replaces the default `Commit` row: titles here do not use the conventional `type(scope): subject` format | WARN |
| Public repo | The change adds a company's name, logo, data, e-mail address or internal path, or a real image, anywhere: code, comments, tests, docs or commit messages. Names of public tools and services the repo uses, and commit co-author trailers, do not count | BUG |
| Direct `gpui` dependency | A `Cargo.toml` lists `gpui` itself instead of going through `gpui-kit` | BUG |
| UI test level | A UI test checks something a unit test can already see | WARN |
| Test in the wrong crate | A test in `ml-app` checks more than how the parts are connected, or a test opens parts that it does not need. See "Where tests go" in `AGENTS.md` | WARN |
| Shared crate | The change adds something to `ml-files`, `ml-label`, `ml-session`, `ml-ui` or `ml-box-ui` that only one other crate uses and that is not the job of that crate in the table of `AGENTS.md` | WARN |
| Speed tests | A test measures time or asserts a time limit, or a benchmark is added | WARN |
| 註解：重述程式 | A new or rewritten comment is not one of those that rule 10 of `AGENTS.md` allows. This includes comments that explain our own choices or excuse the code. The finding says whether to rename, split, add a test or just delete. This replaces the default row with this name | BUG |
