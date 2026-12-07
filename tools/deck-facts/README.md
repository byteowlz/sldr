# deck-facts

Suggests each deck's category and audience with a decision model and files
the confident answers as proposals. Nothing in the library changes until a
person keeps a proposal (Studio: Review panel; CLI: `sldr proposal keep <id>`).

```bash
uv run tools/deck-facts/suggest.py --dry-run          # print, file nothing
uv run tools/deck-facts/suggest.py --deck q3-review   # one deck
uv run tools/deck-facts/suggest.py --all              # also fields already set
```

- Input: `sldr playlist overview --json` (title, description, slide topics,
  languages, `[about]`). That is what the model receives.
- Model: any TypeSafe System One endpoint (`POST /v1/systemone`), by default a
  local [dcsnmkr](https://github.com/byteowlz/dcsnmkr) service serving
  `vllm-sr/d3-lite`. It answers fixed-choice questions with calibrated
  probabilities, so it picks from your lists and never invents text.
- Config: `$XDG_CONFIG_HOME/sldr/deck-facts.toml`, written with defaults on
  first run: endpoint, model, key variable (`SLDR_D3_KEY`), the confidence a
  suggestion needs (`min_confidence`, default 0.6), and the category and
  audience lists. Edit the lists to match your decks.

sldr itself never calls a model (ADR-0004); this script is an agent that
uses the CLI like any other.
