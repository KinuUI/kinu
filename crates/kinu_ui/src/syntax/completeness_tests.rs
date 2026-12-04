use super::*;

fn parse(registry: &LanguageRegistry, language: &str, text: &str) -> SyntaxSnapshot {
    SyntaxSnapshot::parse_with_registry(registry, registry.language(language).unwrap(), Rope::from(text), 0, None, None, &AtomicBool::new(false)).unwrap()
}
fn captures_at(snapshot: &SyntaxSnapshot, text: &str, token: &str) -> Vec<Arc<str>> {
    let start = text.find(token).unwrap();
    snapshot.captures(start..start+token.len()).into_iter().map(|capture| capture.name).collect()
}

#[test]
fn enabled_grammars_compile_canonical_queries_and_aliases_share_instances() {
    let registry = LanguageRegistry::with_builtins().unwrap();
    let cloned = registry.clone();
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    #[cfg(feature="syntax-rust")] pairs.push(("rust", "rs"));
    #[cfg(feature="syntax-json")] pairs.push(("json", "jsonc"));
    #[cfg(feature="syntax-javascript")] pairs.push(("javascript", "js"));
    #[cfg(feature="syntax-typescript")] pairs.push(("typescript", "ts"));
    #[cfg(feature="syntax-python")] pairs.push(("python", "py"));
    #[cfg(feature="syntax-bash")] pairs.push(("bash", "sh"));
    #[cfg(feature="syntax-css")] pairs.push(("css", "scss"));
    #[cfg(feature="syntax-yaml")] pairs.push(("yaml", "yml"));
    #[cfg(feature="syntax-markdown")] pairs.push(("markdown", "md"));
    #[cfg(feature="syntax-markdown")] pairs.push(("markdown_inline", "markdown-inline"));
    for (language, alias) in pairs {
        assert!(Arc::ptr_eq(&registry.language(language).unwrap(), &registry.language(alias).unwrap()));
        assert!(Arc::ptr_eq(&registry.language(language).unwrap(), &cloned.language(language).unwrap()));
    }
    assert!(matches!(registry.language("not-registered"), Err(SyntaxError::UnknownLanguage(_))));
}

#[cfg(all(feature="syntax-html",feature="syntax-javascript",feature="syntax-css"))]
#[test]
fn html_injections_replace_host_tokens_and_unregistered_layers_remain_host_only() {
    let registry = LanguageRegistry::with_builtins().unwrap();
    let source = "<script>const value = 42;</script><style>body { color: red; }</style>";
    let parsed = parse(&registry, "html", source);
    assert!(captures_at(&parsed, source, "const").iter().any(|name| name.starts_with("keyword")));
    assert!(captures_at(&parsed, source, "42").iter().any(|name| name.as_ref()=="number"));
    assert!(captures_at(&parsed, source, "color").iter().any(|name| name.starts_with("property")));
    assert_eq!(parsed.injections.len(), 2);
    let html_only = LanguageRegistry::default();
    let parsed = SyntaxSnapshot::parse_with_registry(&html_only, registry.language("html").unwrap(), Rope::from(source), 0, None, None, &AtomicBool::new(false)).unwrap();
    assert!(parsed.injections.is_empty());
    assert!(!captures_at(&parsed,source,"const").iter().any(|name| name.starts_with("keyword")));
    assert!(parsed.captures(0..8).iter().any(|capture| capture.name.starts_with("tag")));
}

#[cfg(all(feature="syntax-html",feature="syntax-javascript"))]
#[test]
fn edits_inside_injections_and_stale_chains_match_fresh_unicode_parse() {
    let registry = LanguageRegistry::with_builtins().unwrap();
    let source = "<script>const text = 'é';</script>";
    let first = parse(&registry,"html",source);
    let start = source.find('é').unwrap();
    let next = source.replace('é',"日本語");
    let edit = SyntaxEdit {before_revision:0,old_bytes:start..start+2,new_bytes:start..start+9,start:(0,start),old_end:(0,start+2),new_end:(0,start+9)};
    let incremental = SyntaxSnapshot::parse_with_registry(&registry,registry.language("html").unwrap(),Rope::from(next.as_str()),1,Some(&first),Some(&edit),&AtomicBool::new(false)).unwrap();
    let fresh = parse(&registry,"html",&next);
    assert_eq!(incremental.captures(0..next.len()),fresh.captures(0..next.len()));
    assert_eq!(incremental.injections.len(),1);
    let stale = SyntaxEdit{before_revision:99,..edit};
    let rebuilt = SyntaxSnapshot::parse_with_registry(&registry,registry.language("html").unwrap(),Rope::from(next.as_str()),2,Some(&first),Some(&stale),&AtomicBool::new(false)).unwrap();
    assert_eq!(rebuilt.captures(0..next.len()),fresh.captures(0..next.len()));
    assert!(matches!(SyntaxSnapshot::parse_with_registry(&registry,registry.language("html").unwrap(),Rope::from(next.as_str()),2,None,None,&AtomicBool::new(true)),Err(SyntaxError::Cancelled)));
}

#[cfg(all(feature="syntax-markdown",feature="syntax-rust"))]
#[test]
fn markdown_combined_inline_and_fenced_code_share_document_coordinates() {
    let registry = LanguageRegistry::with_builtins().unwrap();
    let source = "**bold**\n\n_italic_\n\n```rust\nfn main() { let n = 42; }\n```\n";
    let parsed = parse(&registry,"markdown",source);
    assert!(captures_at(&parsed,source,"fn").iter().any(|name| name.starts_with("keyword")));
    assert!(captures_at(&parsed,source,"42").iter().any(|name| name.as_ref()=="constant.builtin"));
    let inline = parsed.injections.iter().filter(|layer| layer.language.name()=="markdown_inline").collect::<Vec<_>>();
    assert_eq!(inline.len(),1,"combined inline fragments use one injection tree");
    assert!(inline[0].ranges.len()>=2);
    assert!(parsed.captures(0..source.len()).iter().all(|capture| capture.range.end<=source.len()));
}

#[cfg(feature="syntax-javascript")]
#[test]
fn locals_queries_are_validated_and_retained_without_extra_resolution_policy() {
    let registry=LanguageRegistry::with_builtins().unwrap();
    assert!(registry.language("javascript").unwrap()._locals.is_some());
    assert!(matches!(SyntaxLanguage::with_queries("invalid-query",tree_sitter_javascript::LANGUAGE.into(),"(identifier) @variable","","(missing_node) @local.definition"),Err(SyntaxError::Query(_))));
}

#[cfg(all(feature="syntax-markdown",feature="syntax-rust"))]
#[test]
fn markdown_fenced_rust_preserves_strings_and_punctuation() {
    let registry=LanguageRegistry::with_builtins().unwrap();
    let source="# Note\n\n```rust\nfn main() { let message = \"hello\"; }\n```\n";
    let parsed=SyntaxSnapshot::parse_with_registry(&registry,registry.language("markdown").unwrap(),Rope::from_str(source),0,None,None,&AtomicBool::new(false)).unwrap();
    let captures=parsed.captures(0..source.len());
    assert!(captures.iter().any(|c|c.name.starts_with("string")&&source[c.range.clone()].contains("hello")),"{captures:?}");
    let quoted=source.find("\"hello\"").unwrap();
    assert!(captures.iter().any(|capture|capture.name.as_ref()=="string"&&capture.range==(quoted..quoted+"\"hello\"".len())));
    for token in ["(",")","{","}",";"] {
        assert!(captures_at(&parsed,source,token).iter().any(|name|name.starts_with("punctuation")),"Missing punctuation {token}: {captures:?}");
    }
}

#[cfg(all(feature="syntax-markdown",feature="syntax-rust",feature="syntax-javascript",feature="syntax-python"))]
#[test]
fn markdown_fences_keep_strings_for_registered_languages_and_aliases() {
    let registry=LanguageRegistry::with_builtins().unwrap();
    for (language,code) in [("rs","fn main() { let value = \"日本語\"; }"),("js","const value = \"日本語\";"),("py","value = \"日本語\"")] {
        let source=format!("Before\n\n```{language}\n{code}\n```\nAfter\n");
        let parsed=parse(&registry,"markdown",&source);
        let captures=parsed.captures(0..source.len());
        assert!(captures.iter().any(|capture|capture.name.starts_with("string")&&source[capture.range.clone()].contains("日本語")),"{language}: {captures:?}");
        let begin=source.find(code).unwrap();let end=begin+code.len();
        assert!(captures.iter().filter(|capture|capture.name.starts_with("string")).all(|capture|capture.range.start>=begin&&capture.range.end<=end));
    }
}
