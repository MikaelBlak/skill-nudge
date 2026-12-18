# skill-nudge

**One line of hook text makes Claude Code use your installed skills far more often.**

In a test of 30 real tasks, Claude loaded the right skill **15 times without the hook and 24 times with it.**

```
you type a prompt → skill-nudge (~9 ms) → Claude gets one extra line:
  "before starting, check whether one of your available skills fits this task.
   If one fits, load it with the Skill tool first; otherwise ignore this."
                  → Claude checks its skills before it starts work
```

## Why

Claude Code shows the model a list of your skills, but the model often just starts working without checking that list. You installed `pdf`, `docker-patterns` or `accessibility`, and Claude does the task from scratch anyway.

skill-nudge is a small Rust program that runs as a **`UserPromptSubmit` hook** (a command Claude Code runs every time you send a prompt). It adds a short reminder to Claude's context. It never blocks your prompt, and it stays quiet for slash commands.

## Results

Each of the 30 tasks ran headless (`claude -p`) in a fresh folder with real files (a PDF, a Dockerfile, a buggy web page and so on). A task passes when Claude loads a fitting skill with the Skill tool.

| Setup | No hook | + reminder (default) | + reminder with skill names (`--names`) |
|---|---|---|---|
| **Typical user** | 15/30 | **24/30** | 23/30 |
| User whose plugins already push skills hard | 26/30 | 27/30 | 27/30 |

By task type, typical user:

| Task type | No hook | + reminder |
|---|---|---|
| Direct (the prompt uses the skill's own words) | 4/8 | 8/8 |
| Paraphrase (same need, different words) | 7/18 | 12/18 |
| None (no skill fits, so Claude should load nothing) | 4/4 | 4/4 |

**Why there are no names by default:** the optional `--names` mode adds the 3 skills a keyword search (**BM25**, a classic search-ranking formula) ranks highest. When the names were right, they helped (2 tasks). When all 3 were wrong, Claude loaded no skill at all (3 tasks). The plain reminder came out ahead, so it's the default.

Full method, every table and every case: [docs/findings.md](docs/findings.md).

### Limits of this test

- **Each setup ran once,** so a difference of 1 or 2 tasks is noise. The 15 → 24 jump is the signal.
- **The 30 prompts were written by Claude,** not collected from real users. Real-user prompts are next.
- **One model:** Claude Sonnet, via Claude Code 2.1.x.
- **One machine:** Windows 11, with about 500 skills installed. Linux and macOS should work (the code doesn't depend on the OS), but they haven't been tested.
- **"Typical user"** means the superpowers plugin's own "you MUST use skills" message was switched off and all skills were kept.

## Install

**Windows, no Rust needed:** download `skill-nudge.exe` from the [latest release](https://github.com/MikaelBlak/skill-nudge/releases/latest), put it in `%USERPROFILE%\.claude\bin\`, then jump to step 3.

Check the download against the SHA-256 listed in the release notes:

```powershell
Get-FileHash "$env:USERPROFILE\.claude\bin\skill-nudge.exe" -Algorithm SHA256
```

**From source** (any OS). You need **Rust** (the `cargo` command), from https://rustup.rs.

**1. Build**

```sh
git clone https://github.com/MikaelBlak/skill-nudge
cd skill-nudge
cargo build --release
```

**2. Copy the program somewhere stable.** Copy it out of `target/` so that `cargo clean` or a rebuild can't break the hook.

| OS | Copy `target/release/skill-nudge(.exe)` to |
|---|---|
| Windows | `%USERPROFILE%\.claude\bin\skill-nudge.exe` |
| macOS / Linux | `~/.claude/bin/skill-nudge` |

**3. Add the hook** to `~/.claude/settings.json`. Merge it with any `hooks` section you already have:

```json
{
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "\"C:/Users/YOU/.claude/bin/skill-nudge.exe\" hook",
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

On macOS or Linux, use `"command": "~/.claude/bin/skill-nudge hook"`.

**4. Start a new Claude Code session.** The hook applies only to sessions started after the change.

**Check it works:** in the new session, ask *"Does your context contain a message starting with 'skill-nudge:'?"*. Claude should say yes.

**Uninstall:** delete the `UserPromptSubmit` entry from `settings.json`.

## Commands

| Command | What it does |
|---|---|
| `skill-nudge hook` | Hook mode (default): prints the reminder as hook JSON. About 9 ms |
| `skill-nudge hook --names` | Reminder plus the top 3 matching skill names. Scans your skills, about 50 ms |
| `skill-nudge list` | Lists every skill it finds (personal, project, plugin, synced) |
| `skill-nudge query "<prompt>"` | Shows how the matcher ranks skills for one prompt |
| `skill-nudge eval [file]` | Scores the matcher on a test file (default `testset/prompts.jsonl`) |

The hook always exits with code 0 and prints either valid hook JSON or nothing. An error inside it can never block your prompt.

## Cost

The reminder adds about 40 words to every prompt, including ones like "thanks!". In the test runs, the total cost was about the same with and without the hook ($5.82 vs $6.10 for 30 tasks).

## Project layout

```
src/        Rust: hook, skill scanner, frontmatter parser, BM25 matcher, eval
tests/      scanner integration tests
testset/    labelled prompts, real-work task fixtures, test runners (Node), raw results
docs/       findings.md: every measurement and design decision
```

Run the tests with `cargo test`.

## Roadmap

- Real-user prompts as the main test set
- A matcher precise enough that naming skills beats the plain reminder
- Repeat runs to measure noise
- Prebuilt binaries for macOS and Linux (Windows is in the releases)

## License

MIT. See [LICENSE](LICENSE).
