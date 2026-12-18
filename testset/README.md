# Test set

Prompts, each paired with the skill(s) that should match. Used to score every layer the same way, and to measure Claude's own (native) skill matching as a baseline.

## File format

`prompts.jsonl`: one JSON object per line.

| Field | Meaning |
|---|---|
| `id` | Case number |
| `kind` | `direct` = shares key words with the skill's description. `paraphrase` = same need, different words (hard for word matching). `none` = no skill should match |
| `source` | Who wrote it: `me` (typed by the user) \| `ai` \| `web` |
| `origin` | `typed` \| `ai_model:<name>` \| `site:<url>` |
| `edited` | How much it was changed after collecting: `none` \| `light` \| `heavy` |
| `template` | `true` if it has fill-in slots like `{{topic}}` or "Act as…" boilerplate |
| `length` | `short` (under 30 words) \| `long` |
| `prompt` | What the user types |
| `expect` | Skill names as Claude calls them (`plugin:skill`, or just `skill` for personal skills). Any one counts as a hit. Empty = the tool must stay quiet |

## Slices

A slice is a group of cases scored on its own.

| Slice | Rule | Status |
|---|---|---|
| **Headline** | `source: me` only | Not in the public repo: kept in `testset/private/`. Needs 10-20 typed prompts |
| **AI slice** | `source: ai` | 30 cases, written by Claude (8 direct, 18 paraphrase, 4 none) |
| **Web slice** | `source: web` | Empty. Stress test for prompt-site style ("Act as…", padding words, markdown, `{{slots}}`) |

- **Your own typed prompts stay private.** Keep them in `testset/private/` (git-ignored, never pushed) and score them with `skill-nudge eval testset/private/<file>.jsonl`.
- **Only the headline slice is the real score.** Report every other slice separately, labelled.
- **Target size:** about 10 per source × length group (about 60 total), grown later.
- **Provenance, not detection:** record who wrote each prompt. Never try to guess whether a prompt is AI-written. It isn't reliable and isn't needed.

## Scoring

| Who is scored | A case passes when |
|---|---|
| skill-nudge | An `expect` skill is in the top 3. For `none` cases: nothing is printed |
| Native baseline (`claude -p`) | Claude calls the Skill tool with an `expect` skill. For `none` cases: no skill is called |

Report as `hits / total` per slice, and per kind (for example `ai slice: direct 8/8, paraphrase 9/18, none 4/4`). For skill-nudge, score with prompt cleanup off and on.

## Rules

- Only skills that exist as `SKILL.md` files on disk. Built-in skills (for example `dataviz`, `update-config`, `schedule`) are left out, because the scanner can never find them.
- Don't tune the matcher to these exact prompts. If a fix only helps one case, it is overfitting (= scoring well on the test, badly on real use).
- **Adding AI prompts:** ask the model for *tasks*, never show it skill names, then label `expect` by hand. Use several models.
- **Adding web prompts (licences):**

| Source | Use |
|---|---|
| awesome-chatgpt-prompts | CC0: copying word for word is OK |
| WildChat-1M | ODC-BY: OK with credit. Remove personal data |
| LMSYS-Chat-1M, PromptBase, AIPRM, FlowGPT | Ideas only. Don't copy |

(The LMSYS and PromptBase terms have not been read first-hand.)
