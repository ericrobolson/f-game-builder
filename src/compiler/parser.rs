//! Translate source files into declarations for the registry.
//!

use chumsky::prelude::*;

use super::{DefinitionKind, Spanned};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedStruct {
    pub name: Spanned<String>,
    pub fields: Vec<ParsedField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedComponent {
    pub name: Spanned<String>,
    pub fields: Vec<ParsedField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedField {
    pub ty: Spanned<String>,
    pub name: Spanned<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedDefinition {
    Struct(ParsedStruct),
    Component(ParsedComponent),
}

/// Decode names for lookup while retaining byte ranges in the original JSON.
pub fn parse_dispatch(path: &Path, text: &str) -> serde_json::Result<Vec<Spanned<String>>> {
    let entries: Vec<&serde_json::value::RawValue> = serde_json::from_str(text)?;
    entries
        .into_iter()
        .map(|entry| {
            let raw = entry.get();
            let value: String = serde_json::from_str(raw)?;
            // RawValue borrows this exact occurrence from text. Exclude the surrounding
            // quotes but keep escapes so repeated and multibyte names highlight correctly.
            let start = raw.as_ptr() as usize - text.as_ptr() as usize;
            Ok(Spanned {
                value,
                span: (path.to_owned(), start + 1..start + raw.len() - 1),
            })
        })
        .collect()
}

/// Parse declarations for registration. System and component grammars are pending.
pub fn parse<'a>(
    kind: DefinitionKind,
    path: &'a Path,
    text: &'a str,
) -> Result<Vec<ParsedDefinition>, Vec<Rich<'a, char>>> {
    match kind {
        DefinitionKind::System => Ok(vec![]),
        DefinitionKind::Component => parse_components(path, text)
            .map(|decls| decls.into_iter().map(ParsedDefinition::Component).collect()),
        DefinitionKind::Struct => parse_structs(path, text)
            .map(|decls| decls.into_iter().map(ParsedDefinition::Struct).collect()),
    }
}

fn parse_structs<'a>(
    path: &'a Path,
    text: &'a str,
) -> Result<Vec<ParsedStruct>, Vec<Rich<'a, char>>> {
    struct_decl(path)
        .repeated()
        .collect::<Vec<_>>()
        .padded()
        .then_ignore(end())
        .parse(text)
        .into_result()
}

fn parse_components<'a>(
    path: &'a Path,
    text: &'a str,
) -> Result<Vec<ParsedComponent>, Vec<Rich<'a, char>>> {
    component_decl(path)
        .repeated()
        .collect::<Vec<_>>()
        .padded()
        .then_ignore(end())
        .parse(text)
        .into_result()
}

fn identifier<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, Spanned<String>, extra::Err<Rich<'a, char>>> + Clone {
    text::ascii::ident::<&str, extra::Err<Rich<char>>>()
        .map_with(move |name: &str, e| Spanned {
            value: name.to_owned(),
            span: (path.to_owned(), e.span().into_range()),
        })
        .padded()
}

fn field<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, ParsedField, extra::Err<Rich<'a, char>>> + Clone {
    let ident = identifier(path);
    ident
        .clone()
        .then(ident)
        .then_ignore(just(";").padded())
        .map(|(ty, name)| ParsedField { ty, name })
}

fn record_body<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, Vec<ParsedField>, extra::Err<Rich<'a, char>>> + Clone {
    field(path)
        .repeated()
        .collect::<Vec<_>>()
        .delimited_by(just("{").padded(), just("}").padded())
}

fn struct_decl<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, ParsedStruct, extra::Err<Rich<'a, char>>> + Clone {
    text::ascii::keyword("struct")
        .padded()
        .ignore_then(identifier(path))
        .then(record_body(path))
        .then_ignore(just(";").padded())
        .map(|(name, fields)| ParsedStruct { name, fields })
}

fn component_decl<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, ParsedComponent, extra::Err<Rich<'a, char>>> + Clone {
    text::ascii::keyword("component")
        .padded()
        .ignore_then(identifier(path))
        .then(record_body(path))
        .then_ignore(just(";").padded())
        .map(|(name, fields)| ParsedComponent { name, fields })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_components() {
        let path = Path::new("components.fg");

        let components =
            parse_components(path, "component Dead {}; component Health { i32 value; };").unwrap();

        assert_eq!(components.len(), 2);
        assert_eq!(components[0].name.value, "Dead");
        assert!(components[0].fields.is_empty());
        assert_eq!(components[1].name.value, "Health");
        assert_eq!(components[1].fields.len(), 1);
    }

    #[test]
    fn parses_component_decl() {
        let path = Path::new("transform.fg");

        let decl = component_decl(path)
            .parse("component Transform { Vec2 position; i32 rotation; EntityId parent; };")
            .into_result()
            .unwrap();

        assert_eq!(decl.name.value, "Transform");
        assert_eq!(decl.name.span.1, 10..19);
        assert_eq!(decl.fields.len(), 3);
        assert_eq!(decl.fields[0].ty.value, "Vec2");
        assert_eq!(decl.fields[1].ty.value, "i32");
        assert_eq!(decl.fields[2].ty.value, "EntityId");
    }

    #[test]
    fn dispatch_uses_decoded_names_and_original_byte_ranges() {
        let path = Path::new("dispatch.json");
        let entries = parse_dispatch(path, r#"["M\u006fve","é","é","\u0041"]"#).unwrap();
        let names: Vec<_> = entries
            .iter()
            .map(|entry| {
                assert_eq!(entry.span.0, path);
                (entry.value.as_str(), entry.span.1.clone())
            })
            .collect();
        assert_eq!(
            names,
            [("Move", 2..11), ("é", 14..16), ("é", 19..21), ("A", 24..30)]
        );
    }

    #[test]
    fn malformed_dispatch_is_rejected() {
        for text in ["{}", "[1]", "[", "null"] {
            assert!(
                parse_dispatch(Path::new("dispatch.json"), text).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn parses_multiple_structs() {
        let path = Path::new("math.fg");

        let structs = parse_structs(path, "struct A {}; struct B { A a; };").unwrap();

        assert_eq!(structs.len(), 2);
        assert_eq!(structs[1].fields[0].ty.value, "A");
    }

    #[test]
    fn parses_struct_decl() {
        let path = Path::new("vec2.fg");

        let decl = struct_decl(path)
            .parse("struct Vec2 { i32 x; i32 y; };")
            .into_result()
            .unwrap();

        assert_eq!(decl.name.value, "Vec2");
        assert_eq!(decl.name.span.1, 7..11);
        assert_eq!(decl.fields.len(), 2);
    }

    #[test]
    fn struct_decl_requires_semicolon() {
        let path = Path::new("vec2.fg");

        assert!(struct_decl(path).parse("struct Vec2 {}").has_errors());
    }

    #[test]
    fn parses_record_body() {
        let path = Path::new("vec2.fg");

        let fields = record_body(path)
            .parse("{ i32 x; i32 y; }")
            .into_result()
            .unwrap();

        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].name.value, "x");
        assert_eq!(fields[1].name.value, "y");
    }

    #[test]
    fn parses_empty_struct_body() {
        let path = Path::new("vec2.fg");

        let fields = record_body(path).parse("{}").into_result().unwrap();

        assert!(fields.is_empty());
    }

    #[test]
    fn record_body_requires_closing_brace() {
        let path = Path::new("vec2.fg");

        assert!(record_body(path).parse("{ i32 x;").has_errors());
    }

    #[test]
    fn parses_field() {
        let path = Path::new("vec2.fg");

        let f = field(path).parse("i32 x;").into_result().unwrap();

        assert_eq!(f.ty.value, "i32");
        assert_eq!(f.ty.span.1, 0..3);

        assert_eq!(f.name.value, "x");
        assert_eq!(f.name.span.1, 4..5);
    }

    #[test]
    fn field_requires_semicolon() {
        let path = Path::new("vec2.fg");

        assert!(field(path).parse("i32 x").has_errors());
    }

    #[test]
    fn parses_identifier_with_span() {
        let path = Path::new("vec2.fg");
        let id = identifier(path).parse("  Vec2  ").into_result().unwrap();

        assert_eq!(id.value, "Vec2");
        assert_eq!(id.span, (path.to_owned(), 2..6))
    }
}
