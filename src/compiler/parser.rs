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
    System(ParsedSystem),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedSystemItem {
    Reads(Vec<Spanned<String>>),
    Writes(Vec<Spanned<String>>),
    Description(Spanned<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSystem {
    pub name: Spanned<String>,
    pub items: Vec<Spanned<ParsedSystemItem>>,
}

impl ParsedSystem {
    /// Borrow read references in source order, including duplicates.
    pub fn reads(&self) -> impl Iterator<Item = &Spanned<String>> {
        self.items
            .iter()
            .filter_map(|item| match &item.value {
                ParsedSystemItem::Reads(components) => Some(components),
                _ => None,
            })
            .flatten()
    }

    /// Borrow write references in source order, including duplicates.
    pub fn writes(&self) -> impl Iterator<Item = &Spanned<String>> {
        self.items
            .iter()
            .filter_map(|item| match &item.value {
                ParsedSystemItem::Writes(components) => Some(components),
                _ => None,
            })
            .flatten()
    }

    /// Borrow the first description. Validation reports any repeated clauses.
    pub fn description(&self) -> Option<&Spanned<String>> {
        self.items.iter().find_map(|item| match &item.value {
            ParsedSystemItem::Description(description) => Some(description),
            _ => None,
        })
    }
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

/// Parse declarations for registration.
pub fn parse<'a>(
    kind: DefinitionKind,
    path: &'a Path,
    text: &'a str,
) -> Result<Vec<ParsedDefinition>, Vec<Rich<'a, char>>> {
    match kind {
        DefinitionKind::System => parse_systems(path, text)
            .map(|decls| decls.into_iter().map(ParsedDefinition::System).collect()),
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

fn component_list<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, Vec<Spanned<String>>, extra::Err<Rich<'a, char>>> + Clone {
    identifier(path)
        .separated_by(just(",").padded())
        .allow_trailing()
        .collect::<Vec<_>>()
        .delimited_by(just("[").padded(), just("]").padded())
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

/// Require one complete identifier before using CLI input in a path or declaration.
pub(crate) fn parse_name(input: &str) -> Result<String, String> {
    identifier(Path::new("<argument>"))
        .parse(input)
        .into_result()
        .map(|name| name.value)
        .map_err(|_| format!("Invalid identifier `{input}`"))
}

/// Parse one CLI field using the same grammar as a source file.
pub(crate) fn parse_field(input: &str) -> Result<ParsedField, String> {
    let source = format!("{input};");
    field(Path::new("<field>"))
        .parse(&source)
        .into_result()
        .map_err(|_| format!("Expected a field like `i32 health`, got `{input}`"))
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

fn system_item<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, Spanned<ParsedSystemItem>, extra::Err<Rich<'a, char>>> + Clone {
    let reads = text::ascii::keyword("reads")
        .ignore_then(component_list(path))
        .map(ParsedSystemItem::Reads);

    let writes = text::ascii::keyword("writes")
        .ignore_then(component_list(path))
        .map(ParsedSystemItem::Writes);

    let description = text::ascii::keyword("description")
        .ignore_then(string_literal(path))
        .map(ParsedSystemItem::Description);

    choice((reads, writes, description))
        .then_ignore(just(";"))
        .map_with(move |value, e| Spanned {
            value,
            span: (path.to_owned(), e.span().into_range()),
        })
        .padded()
}

fn system_body<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, Vec<Spanned<ParsedSystemItem>>, extra::Err<Rich<'a, char>>> + Clone {
    system_item(path)
        .repeated()
        .collect::<Vec<_>>()
        .delimited_by(just("{").padded(), just("}").padded())
}

fn system_decl<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, ParsedSystem, extra::Err<Rich<'a, char>>> + Clone {
    text::ascii::keyword("system")
        .padded()
        .ignore_then(identifier(path))
        .then(system_body(path))
        .then_ignore(just(";").padded())
        .map(|(name, items)| ParsedSystem { name, items })
}

fn parse_systems<'a>(
    path: &'a Path,
    text: &'a str,
) -> Result<Vec<ParsedSystem>, Vec<Rich<'a, char>>> {
    system_decl(path)
        .repeated()
        .collect::<Vec<_>>()
        .padded()
        .then_ignore(end())
        .parse(text)
        .into_result()
}

fn string_literal<'a>(
    path: &'a Path,
) -> impl Parser<'a, &'a str, Spanned<String>, extra::Err<Rich<'a, char>>> + Clone {
    let escaped = just('\\').ignore_then(any());

    none_of(['"', '\\'])
        .or(escaped)
        .repeated()
        .delimited_by(just('"'), just('"'))
        .to_slice()
        .try_map(move |raw: &str, span: SimpleSpan| {
            let value = serde_json::from_str::<String>(raw)
                .map_err(|err| Rich::custom(span, err.to_string()))?;

            Ok(Spanned {
                value,
                span: (path.to_owned(), span.into_range()),
            })
        })
        .padded()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_systems() {
        let path = Path::new("game.fg");

        let systems = parse_systems(
            path,
            r#"
            system Initialize {};

            system Movement {
                reads [Velocity];
                writes [Position];
            };

            system Render {
                reads [Position];
            };
            "#,
        )
        .unwrap();

        assert_eq!(systems.len(), 3);

        assert_eq!(systems[0].name.value, "Initialize");
        assert_eq!(systems[1].name.value, "Movement");
        assert_eq!(systems[2].name.value, "Render");

        assert_eq!(systems[0].items.len(), 0);
        assert_eq!(systems[1].items.len(), 2);
        assert_eq!(systems[2].items.len(), 1);
    }

    #[test]
    fn parses_system_decl() {
        let path = Path::new("movement.fg");

        let decl = system_decl(path)
            .parse(
                r#"system Movement {
                    reads [Velocity, Time];
                    writes [Position];
                    description "Update position.";
                };"#,
            )
            .into_result()
            .unwrap();

        assert_eq!(decl.name.value, "Movement");
        assert_eq!(decl.name.span.1, 7..15);
        assert_eq!(decl.items.len(), 3);
    }

    #[test]
    fn parses_system_without_items() {
        let path = Path::new("initialize.fg");

        let decl = system_decl(path)
            .parse("system Initialize {};")
            .into_result()
            .unwrap();

        assert_eq!(decl.name.value, "Initialize");
        assert!(decl.items.is_empty());
    }

    #[test]
    fn parses_system_body() {
        let path = Path::new("movement.fg");

        let items = system_body(path)
            .parse(
                r#"{
                    reads [Velocity, Time];
                    writes [Position];
                    description "Update position.";
                }"#,
            )
            .into_result()
            .unwrap();

        assert_eq!(items.len(), 3);

        assert!(matches!(items[0].value, ParsedSystemItem::Reads(_)));
        assert!(matches!(items[1].value, ParsedSystemItem::Writes(_)));
        assert!(matches!(items[2].value, ParsedSystemItem::Description(_)));
    }

    #[test]
    fn parses_system_description() {
        let path = Path::new("movement.fg");
        let input = r#"description "Update position";"#;

        let item = system_item(path).parse(input).into_result().unwrap();

        let ParsedSystemItem::Description(description) = item.value else {
            panic!("Expected a description declaration");
        };

        assert_eq!(description.value, "Update position");
        assert_eq!(description.span.1, 12..29);
        assert_eq!(item.span.1, 0..input.len());
    }

    #[test]
    fn parses_string_literal_edge_cases() {
        let path = Path::new("movement.fg");

        for (input, expected) in [
            (r#""""#, ""),
            (r#""Hello\nWorld""#, "Hello\nWorld"),
            (r#""Hello\tWorld""#, "Hello\tWorld"),
            (r#""Say \"Hello\"""#, "Say \"Hello\""),
            (r#""C:\\Games""#, "C:\\Games"),
            (r#""こんにちは""#, "こんにちは"),
            (r#""\u0041""#, "A"),
        ] {
            let literal = string_literal(path).parse(input).into_result().unwrap();

            assert_eq!(literal.value, expected);
            assert_eq!(literal.span.1, 0..input.len());
        }
    }

    #[test]
    fn rejects_invalid_string_literals() {
        let path = Path::new("movement.fg");

        for input in [
            r#""unterminated"#,
            r#""invalid\q""#,
            r#""\uZZZZ""#,
            r#"unquoted"#,
            "\"raw\nnewline\"",
        ] {
            assert!(
                string_literal(path).parse(input).has_errors(),
                "Expected syntax error for {input:?}",
            );
        }
    }

    #[test]
    fn parses_string_literal() {
        let path = Path::new("movement.fg");

        let literal = string_literal(path)
            .parse(r#""Update position""#)
            .into_result()
            .unwrap();

        assert_eq!(literal.value, "Update position");
        assert_eq!(literal.span.1, 0..17);
    }

    #[test]
    fn parses_system_writes() {
        let path = Path::new("combat.fg");

        let item = system_item(path)
            .parse("writes [Health, Mana];")
            .into_result()
            .unwrap();

        let ParsedSystemItem::Writes(components) = item.value else {
            panic!("Expected a writes declaration");
        };

        assert_eq!(components.len(), 2);
        assert_eq!(components[0].value, "Health");
        assert_eq!(components[1].value, "Mana");
        assert_eq!(item.span.1, 0..22);
    }

    #[test]
    fn parses_system_reads() {
        let path = Path::new("combat.fg");

        let item = system_item(path)
            .parse("reads [Health, Mana];")
            .into_result()
            .unwrap();

        let ParsedSystemItem::Reads(components) = item.value else {
            panic!("Expected a reads declaration");
        };

        assert_eq!(components.len(), 2);
        assert_eq!(components[0].value, "Health");
        assert_eq!(components[1].value, "Mana");
        assert_eq!(item.span.1, 0..21);
    }

    #[test]
    fn preserves_duplicate_component_references() {
        let path = Path::new("combat.fg");

        let components = component_list(path)
            .parse("[Health, Health]")
            .into_result()
            .unwrap();

        assert_eq!(components.len(), 2);
        assert_ne!(components[0].span, components[1].span);
    }

    #[test]
    fn rejects_malformed_component_lists() {
        let path = Path::new("combat.fg");

        for input in [
            "[Health Mana]",
            "[Health,, Mana]",
            "[,Health]",
            "[Health",
            "Health]",
            "[123]",
        ] {
            assert!(
                component_list(path).parse(input).has_errors(),
                "Expected syntax error for {input}",
            );
        }
    }

    #[test]
    fn parses_multiline_component_list_with_trailing_comma() {
        let path = Path::new("combat.fg");

        let components = component_list(path)
            .parse(
                r#"[
                    Health,
                    Mana,
                ]"#,
            )
            .into_result()
            .unwrap();

        assert_eq!(components.len(), 2);
        assert_eq!(components[0].value, "Health");
        assert_eq!(components[1].value, "Mana");
    }

    #[test]
    fn parses_empty_component_list() {
        let path = Path::new("combat.fg");

        let components = component_list(path).parse("[]").into_result().unwrap();

        assert!(components.is_empty());
    }

    #[test]
    fn parses_component_list() {
        let path = Path::new("combat.fg");

        let components = component_list(path)
            .parse("[Health, Mana, Stamina]")
            .into_result()
            .unwrap();

        assert_eq!(components.len(), 3);
        assert_eq!(components[0].value, "Health");
        assert_eq!(components[1].value, "Mana");
        assert_eq!(components[2].value, "Stamina");

        assert_eq!(components[0].span.1, 1..7);
        assert_eq!(components[1].span.1, 9..13);
        assert_eq!(components[2].span.1, 15..22);
    }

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
