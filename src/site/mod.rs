//! `ortho site`: the model as a website, one page that shows every view, its levels
//! and the tables of requirements, as the VS Code preview does, for readers who never
//! open an editor. A click on a box opens the line that declares it where the site
//! says the model's files are, such as the repository on GitHub at the commit the site
//! was built from.
//!
//! The page is one file with nothing to fetch, so that it can be served from anywhere,
//! a public GitHub Pages site, one published privately inside a company, any web
//! server, or opened from disk. It runs the VS Code preview's own script, `preview.js`,
//! with `site.js` doing for it what VS Code does; both those and the preview's
//! stylesheet are copies `cargo xtask zed-grammar` makes, since crates.io gets only
//! `src/`.
use crate::lsp::requirement_lines;
use crate::model::views::{DiagramKind, diagram_kind, view_heading};
use crate::parser::workspace::Workspace;
use crate::pipeline::{ModelRendering, render_views};
use crate::render::theme::Theme;
use serde_json::json;

const PAGE: &str = include_str!("site.html");
const SITE_CSS: &str = include_str!("site.css");
const SITE_JS: &str = include_str!("site.js");
const PREVIEW_CSS: &str = include_str!("preview.css");
const PREVIEW_JS: &str = include_str!("preview.js");
const ZOOM_JS: &str = include_str!("zoom.js");
const LEVELS_JS: &str = include_str!("../lsp/levels.js");
const MARKDOWN_JS: &str = include_str!("../lsp/markdown.js");

/// The page of a model, and how many views it shows.
pub struct Site {
    pub html: String,
    pub views: usize,
    /// What rendering found: views skipped and views too big for their page.
    pub rendering: ModelRendering,
}

/// The page of the model in `workspace`, named `name`. `source` is where the model's
/// files are, as the folder ortho runs in: a box opens its line at
/// `<source>/<file>#L<line>`. Without it, a box opens nothing. A table of requirements
/// links to the model from the folder ortho runs in, so that its links lead there too.
pub fn site(workspace: &Workspace, theme: &Theme, name: &str, source: Option<&str>) -> Result<Site, String> {
    let ast = &workspace.ast;
    let rendering = render_views(workspace, theme, ".")?;
    let mut requirements = json!({ "byId": {}, "byName": {} });
    let mut views = Vec::new();
    for rendered in &rendering.rendered {
        let markdown = rendered.file.ends_with(".md");
        if diagram_kind(ast, rendered.view) == DiagramKind::Requirements {
            requirement_lines(workspace, rendered.view, &mut requirements);
        }
        let content = rendered.result.content.as_str();
        views.push(json!({
            "file": rendered.file,
            "heading": view_heading(ast, rendered.view),
            "summary": rendered.result.summary,
            "svg": if markdown { "" } else { content },
            "markdown": if markdown { content } else { "" },
        }));
    }
    let count = views.len();
    let model = json!({ "folder": name, "source": source.unwrap_or(""), "views": views, "requirements": requirements });
    let html = PAGE
        .replace("{{version}}", env!("CARGO_PKG_VERSION"))
        .replace("{{title}}", &escape(name))
        .replace("{{site.css}}", SITE_CSS)
        .replace("{{preview.css}}", PREVIEW_CSS)
        .replace("{{markdown.js}}", MARKDOWN_JS)
        .replace("{{levels.js}}", LEVELS_JS)
        .replace("{{zoom.js}}", ZOOM_JS)
        .replace("{{site.js}}", SITE_JS)
        .replace("{{preview.js}}", PREVIEW_JS)
        // Last, so nothing in the model is read as a place to fill.
        .replace("{{model}}", &script_text(&model.to_string()));
    Ok(Site { html, views: count, rendering })
}

/// Text set in HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// JSON set in a `<script>` element: no `<` in it, so neither `</script>` nor `<!--`
/// in a name or a table can end or upset the element. JSON reads `\u003c` as `<`.
fn script_text(json: &str) -> String {
    json.replace('<', "\\u003c")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_written_into_the_page_ends_a_script_or_a_style_early() {
        for (name, text) in [
            ("site.css", SITE_CSS),
            ("preview.css", PREVIEW_CSS),
            ("markdown.js", MARKDOWN_JS),
            ("levels.js", LEVELS_JS),
            ("zoom.js", ZOOM_JS),
            ("site.js", SITE_JS),
            ("preview.js", PREVIEW_JS),
        ] {
            let lower = text.to_lowercase();
            assert!(!lower.contains("</script") && !lower.contains("</style") && !lower.contains("<!--"), "{name}");
        }
        assert_eq!(script_text(r#"{"a":"</script><!--"}"#), r#"{"a":"\u003c/script>\u003c!--"}"#);
    }
}
