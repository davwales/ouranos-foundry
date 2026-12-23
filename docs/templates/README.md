# Templates

| Template | For |
|---|---|
| [issues/feature.md](issues/feature.md) | A new crate, or something new in one |
| [issues/bug.md](issues/bug.md) | Something broken |
| [issues/tech-debt.md](issues/tech-debt.md) | Cleanup that games don't notice |
| [pull-request.md](pull-request.md) | Every pull request |

- **An issue should be enough to finish the work without asking.** Say what done looks like in a way a test or a
  picture can show.
- **Issue titles:** `<Area> | <Title>`, where the area is a crate without its prefix (`Effects`) or
  `Tooling`.
- **Labels:** `bug`, `enhancement` or `refactor`, a priority (`priority:P1` to `P3`), and `demo` if
  the owner has to see, hear or feel the result.
- **Pull request titles:** Conventional Commits, `<type>[!]: <summary>`. `!` means a game has to
  change its code.
- **Keep it short.** A few bullets per section, and nothing the diff already says.
