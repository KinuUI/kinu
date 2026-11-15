//! Built-in grammars are independently optional; applications can register their own.
use super::{LanguageRegistry, SyntaxError};
#[allow(unused_imports)]
use super::SyntaxLanguage;

impl LanguageRegistry {
    /// Registers only the grammars enabled through `syntax-*` Cargo features.
    pub fn with_builtins() -> Result<Self, SyntaxError> {
        #[allow(unused_mut)]
        let mut registry = Self::default();
        #[cfg(feature = "syntax-rust")]
        registry.register(SyntaxLanguage::with_queries("rust", tree_sitter_rust::LANGUAGE.into(),
            include_str!("queries/rust/highlights.scm"), include_str!("queries/rust/injections.scm"), "")?, &["rs"]);
        #[cfg(feature = "syntax-json")]
        registry.register(SyntaxLanguage::with_queries("json", tree_sitter_json::LANGUAGE.into(),
            include_str!("queries/json/highlights.scm"), "", "")?, &["jsonc"]);
        #[cfg(feature = "syntax-javascript")]
        registry.register(SyntaxLanguage::with_queries("javascript", tree_sitter_javascript::LANGUAGE.into(),
            include_str!("queries/javascript/highlights.scm"), include_str!("queries/javascript/injections.scm"), tree_sitter_javascript::LOCALS_QUERY)?, &["js"]);
        #[cfg(feature = "syntax-typescript")]
        registry.register(SyntaxLanguage::with_queries("typescript", tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            include_str!("queries/typescript/highlights.scm"), include_str!("queries/javascript/injections.scm"), tree_sitter_typescript::LOCALS_QUERY)?, &["ts"]);
        #[cfg(feature = "syntax-tsx")]
        registry.register(SyntaxLanguage::with_queries("tsx", tree_sitter_typescript::LANGUAGE_TSX.into(),
            tree_sitter_typescript::HIGHLIGHTS_QUERY, "", tree_sitter_typescript::LOCALS_QUERY)?, &[]);
        #[cfg(feature = "syntax-python")]
        registry.register(SyntaxLanguage::with_queries("python", tree_sitter_python::LANGUAGE.into(),
            tree_sitter_python::HIGHLIGHTS_QUERY, "", "")?, &["py"]);
        #[cfg(feature = "syntax-go")]
        registry.register(SyntaxLanguage::with_queries("go", tree_sitter_go::LANGUAGE.into(),
            include_str!("queries/go/highlights.scm"), "", "")?, &[]);
        #[cfg(feature = "syntax-bash")]
        registry.register(SyntaxLanguage::with_queries("bash", tree_sitter_bash::LANGUAGE.into(),
            tree_sitter_bash::HIGHLIGHT_QUERY, "", "")?, &["sh"]);
        #[cfg(feature = "syntax-css")]
        registry.register(SyntaxLanguage::with_queries("css", tree_sitter_css::LANGUAGE.into(),
            tree_sitter_css::HIGHLIGHTS_QUERY, "", "")?, &["scss"]);
        #[cfg(feature = "syntax-toml")]
        registry.register(SyntaxLanguage::with_queries("toml", tree_sitter_toml_ng::LANGUAGE.into(),
            tree_sitter_toml_ng::HIGHLIGHTS_QUERY, "", "")?, &[]);
        #[cfg(feature = "syntax-yaml")]
        registry.register(SyntaxLanguage::with_queries("yaml", tree_sitter_yaml::LANGUAGE.into(),
            tree_sitter_yaml::HIGHLIGHTS_QUERY, "", "")?, &["yml"]);
        #[cfg(feature = "syntax-html")]
        registry.register(SyntaxLanguage::with_queries("html", tree_sitter_html::LANGUAGE.into(),
            include_str!("queries/html/highlights.scm"), include_str!("queries/html/injections.scm"), "")?, &[]);
        #[cfg(feature = "syntax-markdown")]
        registry.register(SyntaxLanguage::with_queries("markdown", tree_sitter_md::LANGUAGE.into(),
            include_str!("queries/markdown/highlights.scm"), include_str!("queries/markdown/injections.scm"), "")?, &["md", "mdx"]);
        #[cfg(feature = "syntax-markdown")]
        registry.register(SyntaxLanguage::with_queries("markdown_inline", tree_sitter_md::INLINE_LANGUAGE.into(),
            include_str!("queries/markdown_inline/highlights.scm"), "", "")?, &["markdown-inline"]);
        Ok(registry)
    }
}
