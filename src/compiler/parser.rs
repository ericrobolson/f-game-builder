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
pub struct ParsedField {
    pub ty: Spanned<String>,
    pub name: Spanned<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedDefinition {
    Struct(ParsedStruct),
}

/// Placeholder until the DSL syntax is defined. Return spans over names only.
/// The stub yields no declarations, so every dispatch name is currently unresolved.
pub fn parse<'a>(
    kind: DefinitionKind,
    path: &'a Path,
    text: &'a str,
) -> Result<Vec<ParsedDefinition>, Vec<Rich<'a, char>>> {
    match kind {
        DefinitionKind::System => Ok(vec![]),
        DefinitionKind::Component => Ok(vec![]),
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

fn struct_body<'a>(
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
        .then(struct_body(path))
        .then_ignore(just(";").padded())
        .map(|(name, fields)| ParsedStruct { name, fields })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn parses_struct_body() {
        let path = Path::new("vec2.fg");

        let fields = struct_body(path)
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

        let fields = struct_body(path).parse("{}").into_result().unwrap();

        assert!(fields.is_empty());
    }

    #[test]
    fn struct_body_requires_closing_brace() {
        let path = Path::new("vec2.fg");

        assert!(struct_body(path).parse("{ i32 x;").has_errors());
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
