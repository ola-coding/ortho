<!-- Copied from ortho's ai/AGENTS.md by `cargo xtask vscode-grammar`. -->

# SysML v2 models

The `.sysml` files in this project are SysML v2 models that ortho draws as architecture views. Before you write, change or review one, read `.claude/skills/sysml-v2-ortho/SKILL.md` and the files beside it, and obey them.

- To start one with the user, ask, draft and draw one view at a time. Do not write the full model at once.
- After each change, run `ortho check <model folder>`. Correct the cause of each error and warning. Do not delete the line that has the problem.
- If a view is too big for its page, divide it into levels. Never drop elements to make it fit.
