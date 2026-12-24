use super::*;
use std::collections::{HashMap, hash_map::Entry};

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];

    for system in ctx.systems {
        validate_clauses(system, &mut diagnostics);
        validate_access_patterns(ctx, system, &mut diagnostics);
    }

    diagnostics
}

fn validate_access_patterns(
    ctx: &ValidationContext,
    system: &ParsedSystem,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut reads = vec![];
    let mut writes = HashMap::new();

    // Verify components exist
    for item in &system.items {
        let components = match &item.value {
            parser::ParsedSystemItem::Reads(spanneds) => {
                reads.extend(spanneds.clone());
                spanneds
            }
            parser::ParsedSystemItem::Writes(spanneds) => {
                for component in spanneds {
                    writes
                        .entry(component.value.as_str())
                        .or_insert(&component.span);
                }
                spanneds
            }
            parser::ParsedSystemItem::Description(_) => continue,
        };

        validate_access_list(ctx.registry, components, diagnostics);
    }

    // Verify no overlap between reads + writes.
    for read in reads {
        let name = read.value.as_str();

        if let Some(write) = writes.remove(name) {
            if ctx.registry.get(DefinitionKind::Component, name).is_some() {
                diagnostics.push(Diagnostic::ConflictingComponentAccess {
                    read,
                    write: write.clone(),
                })
            }
        }
    }
}

fn validate_clauses(system: &ParsedSystem, diagnostics: &mut Vec<Diagnostic>) {
    let mut seen = HashMap::new();

    for item in &system.items {
        let clause = match &item.value {
            parser::ParsedSystemItem::Reads(_) => "reads",
            parser::ParsedSystemItem::Writes(_) => "writes",
            parser::ParsedSystemItem::Description(_) => "description",
        };

        match seen.entry(clause) {
            Entry::Vacant(slot) => {
                slot.insert(&item.span);
            }
            Entry::Occupied(entry) => {
                diagnostics.push(Diagnostic::DuplicateSystemClause {
                    clause,
                    original: (*entry.get()).clone(),
                    duplicate: item.span.clone(),
                });
            }
        }
    }
}

fn validate_access_list(
    registry: &Registry,
    components: &[Spanned<String>],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = HashMap::new();

    for component in components {
        let name = component.value.as_str();

        // Ensure the referenced component exists.
        if registry.get(DefinitionKind::Component, name).is_none() {
            diagnostics.push(Diagnostic::UnknownComponent(component.clone()));
            continue;
        }

        // Preserve the first reference for duplicate diagnostics.
        match seen.entry(name) {
            Entry::Vacant(slot) => {
                slot.insert(&component.span);
            }
            Entry::Occupied(entry) => {
                diagnostics.push(Diagnostic::DuplicateComponentAccess {
                    original: (*entry.get()).clone(),
                    duplicate: component.clone(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
