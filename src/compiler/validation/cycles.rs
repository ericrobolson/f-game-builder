use super::*;
use crate::dsl::PrimitiveType;
use std::collections::{HashMap, HashSet};

type Graph<'a> = HashMap<&'a str, Vec<&'a Spanned<String>>>;

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut errors = vec![];

    for cycle in struct_cycles(ctx) {
        if let Some((last, rest)) = cycle.split_last() {
            errors.push(Diagnostic::RecursiveStruct {
                closing: (**last).clone(),
                via: rest.iter().copied().cloned().collect(),
            })
        }
    }

    errors
}

/// Builds an adjacency list of struct dependencies. Each edge retains its source.
fn struct_dependencies<'a>(ctx: &ValidationContext<'a>) -> Graph<'a> {
    let mut graph = HashMap::new();
    for decl in ctx.structs {
        let mut edges = vec![];
        for field in &decl.fields {
            if let Some(PrimitiveType::Struct(_)) = ctx.registry.resolve_type(&field.ty.value) {
                edges.push(&field.ty)
            }
        }

        graph.insert(decl.name.value.as_str(), edges);
    }

    graph
}

/// Returns recursive struct dependencies using DFS.
fn struct_cycles<'b>(ctx: &ValidationContext<'b>) -> Vec<Vec<&'b Spanned<String>>> {
    fn visit<'a>(
        name: &'a str,
        graph: &Graph<'a>,
        active: &mut HashMap<&'a str, usize>,
        done: &mut HashSet<&'a str>,
        path: &mut Vec<&'a Spanned<String>>,
        cycles: &mut Vec<Vec<&'a Spanned<String>>>,
    ) {
        if done.contains(name) {
            return;
        }

        active.insert(name, path.len());

        for &edge in &graph[name] {
            let next = edge.value.as_str();
            path.push(edge);

            if let Some(&start) = active.get(next) {
                cycles.push(path[start..].to_vec());
            } else {
                visit(next, graph, active, done, path, cycles);
            }
            path.pop();
        }

        active.remove(name);
        done.insert(name);
    }

    let graph = struct_dependencies(ctx);

    let mut active = HashMap::new();
    let mut done = HashSet::new();
    let mut path = vec![];
    let mut cycles = vec![];

    for decl in ctx.structs {
        visit(
            &decl.name.value,
            &graph,
            &mut active,
            &mut done,
            &mut path,
            &mut cycles,
        );
    }

    cycles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_struct_dependencies() {
        let project = struct_fixture("struct A { i32 x; B b; }; struct B { A a; };");
        let graph = struct_dependencies(&project.validation_context());
        assert_eq!(graph["A"].len(), 1);
        assert_eq!(graph["A"][0].value, "B");
        assert_eq!(graph["B"][0].value, "A");
        assert_eq!(graph["A"][0].span.1, 18..19);
    }

    #[test]
    fn detects_only_recursive_paths() {
        let project = struct_fixture(
            r#"
            struct Root { A a; B b; };
            struct A { C c; };
            struct B { C c; };
            struct C {};
            struct X { Y y; };
            struct Y { X x; };
            struct Z { Z first; Z second; };
        "#,
        );
        // A shared dependency is legal. Each self-reference closes its own path.
        let cycles = struct_cycles(&project.validation_context());
        assert_eq!(cycles.len(), 3);
        assert_eq!(cycles[0].len(), 2);
        assert_eq!(cycles[0][0].value, "Y");
        assert_eq!(cycles[0][1].value, "X");
        assert_eq!(cycles[1].len(), 1);
        assert_eq!(cycles[2].len(), 1);
        assert_eq!(cycles[1][0].value, "Z");
        assert_eq!(cycles[2][0].value, "Z");
        assert_ne!(cycles[1][0].span, cycles[2][0].span);
    }
}
