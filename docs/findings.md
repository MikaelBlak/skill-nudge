# Findings (2026-12-16)

## From official Claude Code docs (code.claude.com, via page summaries, not raw pages)

- Claude already sees every skill's name and description, but only within a budget of 1% of the context window. On overflow, descriptions of the least-used skills are dropped first. Each entry is cut at 1,536 characters.
- Settings: `skillListingBudgetFraction`, `skillListingMaxDescChars`, env `SLASH_COMMAND_TOOL_CHAR_BUDGET`.
- No built-in skill ranking or suggestion. `/skill-doctor` already reports unused skills.
- `UserPromptSubmit` hook: stdin JSON has `prompt`, `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`. Output via plain stdout or `hookSpecificOutput.additionalContext`. Exit 2 blocks the prompt. Default timeout 30 s. Output cap 10,000 chars. No matcher.
- Windows: exec form runs a `.exe` directly, no shell.
- Plugins can ship a hook and skills together. `${CLAUDE_PLUGIN_DATA}` survives updates.
- Not confirmed: whether a `PostToolUse` hook sees the Skill tool; plugin install path on disk.

## From scanning this PC

- About 500 unique skills, 2,374 `SKILL.md` files. Roughly 100,000 description characters, far over the listing budget.
- Each ECC skill exists 8 times: `cache/` and `marketplaces/` copies, each with the real one plus `docs/ja-JP`, `docs/zh-CN` and `pi/core` copies. Picking by folder name alone can return a Japanese translation.
- The real copy is `<installPath>/skills/<name>/SKILL.md`, where `installPath` comes from `~/.claude/plugins/installed_plugins.json`.
- `~/.claude/skills/.trash/` holds deleted skills. Skip it.
- Many descriptions use YAML multi-line form (`description: >`). The parser must handle it.
- Files are UTF-8 with non-ASCII text (dashes, Japanese). Read as UTF-8, strip a BOM if present.

## From a side chat on AI-written prompts (2026-12-16)

**Test set**
- Headline score uses only prompts the user typed (`source: me`). AI-written and prompt-site prompts are separate stress-test slices.
- Prompt-site style ("Act as…" role lines, padding words like "comprehensive", "robust", "delve", markdown, `{{slots}}`) likely causes false BM25 matches. Very long prompts (1,000+ words) may let generic skills creep into the top 3. Not measured yet.
- Start with about 10 prompts per source × length group (about 60), grow later.
- The first 30 prompts were written by Claude, so their baseline is an AI-slice score, not the headline.

**Detecting AI-written prompts: don't**
- Not reliable, especially for short prompts. Watermarks need the provider's key and long text, and paraphrasing removes them. Punctuation and formatting signals are weak and easy to fake.
- OpenAI's own detector caught 26% of AI text and wrongly flagged 9% of human text. It was withdrawn in July 2023.
- Decision: record provenance (who wrote each prompt), never detect.

**Runtime idea for v0.1 (works the same for any writing style)**

```
prompt → strip zero-width chars, markdown, {{slots}}
       → drop role/boilerplate lines + padding words
       → cap at ~200 words → BM25 → top 3
```

- Keep the noun after "act as" ("act as a code reviewer" points at a review skill).
- Build the padding-word list only from words that are common in prompts but rare in the ~500 skill descriptions.
- Score with cleanup off and on, to prove it helps.

## v0.1 first run (2026-12-16)

- Scanner finds 423 loadable skills. Scan + index: 35-59 ms in-process. Hook end-to-end about 111 ms from Git Bash (includes process start). Target was under 50 ms, so a saved index is worth adding.
- AI slice (30): **18/30** at min_score 6. direct 8/8, paraphrase 7/18, none 3/4. Cleanup on and off score the same (these prompts have no padding).
- Cutoff sweep: best 19/30 at min_score 7-8. Kept at 6, because picking the best value on the same 30 prompts is overfitting.
- User's 7 pending prompts (unconfirmed draft labels): 5/7 with cleanup, 4/7 without. Cleanup kept #102 quiet by removing "best".
- Typical misses: paraphrases with no shared words ("make it look nicer" vs "visual design"; "huge image, shrink it" without "docker").
- Same-name skills from different plugins (`anthropic-skills:deep-research` and `ecc:deep-research`) take two of the three slots. Relevant to the v0.6 conflict check.
- Web slice blocked: Reddit is not reachable by the search and fetch tools. The CC0 prompt list (f/prompts.chat, formerly awesome-chatgpt-prompts) is a single 11.9 MB file, too big to fetch, so it would need a download.

## Native baseline (2026-12-16)

Script: `testset/baseline.mjs` (headless `claude -p`, empty folder, only the Skill tool allowed). Results in `testset/baseline-choice.jsonl`.

| | Native (choice mode) | skill-nudge v0.1 |
|---|---|---|
| direct | 8/8 | 8/8 |
| paraphrase | 18/18 | 7/18 |
| none | 4/4 | 3/4 |
| **total (AI slice)** | **30/30** | **18/30** |

- skill-nudge got no case right that native missed (both 18, only native 12, only nudge 0).
- Cost of the native run: $4.67 (API-price figure reported by the CLI).
- **Choice mode** asks Claude to *name* the skill without doing the task. It is an upper bound: being asked directly helps.
- **Act mode** (the prompt as is) was tried on 2 cases only. For "Extract the tables from this PDF", Claude searched for the file, found none and asked for it, without loading a skill. Our prompts point at files and sites that do not exist, so act mode can't be scored fairly yet.
- Blocking the Skill tool also hides the skill list from Claude (it answered NONE for the PDF case). Choice mode must keep Skill available.
- Headless Claude listed 510 skills. skill-nudge found 423 at first and 485 later in the same session (synced skills changed during the session). Built-in skills and plugin commands are probably the rest.
- **Meaning:** with ~500 skills, Claude can still *find* the right skill when asked, even for paraphrases. The planned kill rule (native about 27/30 or better) is met for the "find the skill" job. The open question is whether Claude *loads* skills by itself in real work (act mode).

## Core goal and real-work test (2026-12-16)

**Core goal (from the user):** Claude must *load* a suitable skill during real work, not only be able to name one.

- Test: `testset/act/run.mjs`, 30 tasks with real files (`testset/act/fixtures/`, made by `make-fixtures.mjs`). Three arms: native, reminder hook (no names), skill-nudge hook (same wording + top 3 names).
- Trial (3 tasks: PDF, Docker, none): native 3/3, skill-nudge 3/3. Every load happened before the work started. With real files, Claude loaded the PDF skill it skipped when the file was missing.
- **Bug found and fixed:** plain-stdout hook output did not reach Claude's context in headless runs (Claude answered "NO-HINT"). The hook now prints the documented JSON `hookSpecificOutput.additionalContext`, and Claude quotes it back correctly.
- Your normal setup has other hooks running in every arm, including superpowers' "you MUST use skills" SessionStart hook. That probably raises native loading rates, and it is part of the real setup being measured.

## Real-work results, 30 tasks × 3 arms (2026-12-17)

20 runs first hit a usage limit (exit 1, $0, no tools) and were re-run with `--append`. Final, 0 errors:

| Arm | Total | Direct | Paraphrase | None | Cost |
|---|---|---|---|---|---|
| native | 26/30 | 7/8 | 15/18 | 4/4 | $6.25 |
| remind (no names) | 27/30 | 8/8 | 15/18 | 4/4 | $6.25 |
| nudge (top 3 names) | 27/30 | 8/8 | 15/18 | 4/4 | $6.13 |

- Every skill load happened before the work started (23/23, 24/24, 23/23).
- **#15 budget sheet, #16 slides:** never loaded xlsx/pptx in any arm. Claude used the **Artifact tool** instead (made a page). A different valid route, so the labels are probably too strict for this setup.
- **#4 API design, #22 explainer video:** native missed (#22 loaded `artifact-design`, a built-in skill). Both the reminder and skill-nudge fixed these.
- **#12 YouTube:** skill-nudge **lost** it. It named 3 wrong video skills (`short-video-distribution`...), and Claude skipped `agent-reach`, which it loads natively. **Wrong names do harm.**
- **#20 accessibility:** the reminder arm loaded `ecc:frontend-a11y`, also a sensible skill. A strict-label fail.
- **Meaning:** with this setup (including superpowers' "MUST use skills" hook), Claude already loads a suitable skill in most real tasks. A plain reminder gives +1. Naming skills gives nothing extra and risks steering Claude wrong. Differences of 1 task in 30 are within noise. Not repeated yet.
- **Untested:** a typical user without the superpowers hook may have a much bigger gap.

## Typical-user test, no superpowers start message (2026-12-17)

Setup: `run.mjs --plain` sets `CURSOR_PLUGIN_ROOT` for the run, so superpowers' "you MUST use skills" SessionStart text goes out in a format Claude Code ignores. All 510 skills stay loaded (checked with `probe-superpowers.mjs`: message gone, `superpowers:brainstorming` still listed). No files changed.

| Arm | Total | Direct | Paraphrase | None |
|---|---|---|---|---|
| native (with superpowers message) | 26/30 | 7/8 | 15/18 | 4/4 |
| **native, typical user** | **15/30** | 4/8 | 7/18 | 4/4 |
| **reminder, typical user** | **24/30** | 8/8 | 12/18 | 4/4 |

- **Without a push, Claude loads a suitable skill in only half of real tasks (15/30).** It missed even direct matches (TDD, git workflow, skill creation).
- **A one-line reminder on each prompt raises this to 24/30 (+9).** Almost as good as superpowers' long start message (26/30).
- The reminder still missed #19 Postgres, #22 explainer video, #26 login security, all of which the superpowers setup got. Naming skills might help there. `nudge --plain` has not been run yet.
- **Product meaning:** the core gap is real for a typical user, and a per-prompt reminder closes most of it. That confirms the core goal. Whether names add value on top is the next test.

## Named suggestions for a typical user (2026-12-17)

| Arm (typical user, no superpowers message) | Total | Direct | Paraphrase | None |
|---|---|---|---|---|
| native | 15/30 | 4/8 | 7/18 | 4/4 |
| reminder (no names) | **24/30** | 8/8 | 12/18 | 4/4 |
| skill-nudge (reminder + top 3 names) | 23/30 | 8/8 | 11/18 | 4/4 |

Every case where reminder and skill-nudge differ:

| Case | skill-nudge named | Outcome |
|---|---|---|
| #20 accessibility | is-agentic, **accessibility**, messages-ops | names won |
| #22 explainer video | **manim-video**, videodb | names won |
| #10 app freezes | idea-generation, product-lens, platform-factory (all wrong) | names lost: Claude loaded nothing |
| #12 YouTube transcript | short-video-distribution, video-editing, remotion (all wrong) | names lost: Claude loaded nothing |
| #18 shrink image | vercel-functions, platform-factory, fal-ai-media (all wrong) | names lost: Claude loaded nothing |

- **Right names help, wrong names hurt.** When every named skill is wrong, Claude seems to trust the list, sees nothing fitting, and skips skills entirely, even ones it loads with a plain reminder.
- BM25 score does not separate right from wrong lists here: the wrong tops scored 7.5-11.8, the right ones 9.0 and 17.9. A simple "names only above score X" rule would not fix it.
- **Product meaning:** the reminder is the proven core (15 → 24/30). Names are only worth adding with a matcher much more precise than BM25. Until then they do net harm.
- Total spend on headless runs so far: about $51 (API-price figures).

**Not verified** (quoted from memory in the side chat): the Kobak "delve" study, the Liang study on detectors and non-native writers, Binoculars accuracy, and the LMSYS and PromptBase licence terms.

## Decision: v0.1 is reminder-first (2026-12-17)

Based on the typical-user test above (reminder 24/30, names 23/30, native 15/30).

| Command | What it prints | Speed (avg of 10, this PC) |
|---|---|---|
| `skill-nudge` or `skill-nudge hook` | the plain reminder, for every normal prompt | ~9 ms (no skill scan) |
| `skill-nudge hook --names` | reminder + up to 3 BM25 skill names (the old default) | ~50 ms |
| `skill-nudge remind` | same as the default (old name, kept for scripts) | ~9 ms |

- Still quiet for slash commands, empty prompts and bad JSON, and still always exits 0.
- `testset/act/run.mjs` now runs `hook` for the remind arm and `hook --names` for the nudge arm, so old results stay comparable.
- Names come back as the default only when a better matcher beats the reminder on the real-work test.
