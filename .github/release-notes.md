<!-- Notes for ortho 1.1.0: the Release workflow puts them above the list of pull requests, but only while this first line names the version it releases. -->
ortho 1.1.0 puts the model on the web, for people who review it on GitHub rather than in an editor.

## What's new

- **`ortho site`** writes the model as one web page, `index.html`: every view, its levels and the requirements, to click through as in the VS Code preview. The page fetches nothing, so it can be hosted inside a company, on GitHub Pages published privately on Enterprise Cloud (GHE.com included) or any web server, or opened from disk. With `--source`, a click on a box or a requirement opens the line that declares it, on GitHub at the commit the page was built from. The [README](https://github.com/ola-coding/ortho#in-ci) gives one workflow that checks the model, renders its diagrams and publishes the site. Click through the examples: the [coffee machine](https://ola-coding.github.io/ortho/coffee-machine/), the [survey drone](https://ola-coding.github.io/ortho/survey-drone/) and the [web shop](https://ola-coding.github.io/ortho/web-shop/).
- **The problem codes are in [LANGUAGE.md](https://github.com/ola-coding/ortho/blob/main/LANGUAGE.md#problem-codes)**, which the AI instructions include, so agents read what each code means. Each warning links to the rule it checks. Run `ortho init --force` to update your instructions.
- **A shorter README:** a front door, half as long.

## Get it

- **VS Code:** update the Ortho extension from the Marketplace or Open VSX; it carries ortho 1.1.0.
- **Command line:** `cargo install ortho`, or download an archive below for Linux, Windows or macOS (SHA-256 sums in `SHA256SUMS`).
- **In CI,** pin the version, `releases/download/v1.1.0/`: views may be redrawn in any release.
