//! ortho renders the six architectural views as SVG from SysML v2 model files.
//! A model goes through `parser`, `model`, `diagrams`, `layout` and `render` in turn;
//! `pipeline` runs them for a view, `check` gathers what they find wrong, `site`
//! writes the model as a website, and `import` writes requirements from ReqIF.
pub mod check;
pub mod diagrams;
pub mod import;
pub mod init;
pub mod layout;
pub mod lsp;
pub mod model;
pub mod parser;
pub mod pipeline;
pub mod render;
pub mod site;
