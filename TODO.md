Do this mainly by hand.

- [x] Add simple diagnostics
- [x] Add ability to define + parse structs
- [x] Validate duplicate fields on structs
- [x] Add validation of structs referencing other structs
- [x] Add in detecting recursive type definitions for structs
- [x] Refactor semantic validation
- [x] Add ability to define components
- [x] Add lowering of structs + components to dsl
- [x] Define system syntaxt
- [x] Parse system
- [x] Register systems
- [x] Validate systems & components & access
- [x] Lower systems
- [x] Lower dispatch ordering
- [x] Add validation of reads/writes on components + systems
- [x] CLI
- - [x] fgb init - initialize a project
- - [x] fgb help - Get help
- - [x] fgb check - validate project files
- - [x] fgb inspect definitions|schedule - inspect definitions
- - [x] fgb add component|struct|system - build out stubs of systems/components/etc
- - [x] fgb schedule "system-id" - registers a system to the dispatch file by appending it last.
- [ ] fgb build - compile a project + generate artifacts.
- - [ ] Add a 'project.json' file which allows you to specify the target language
- - [ ] Generate read only instances of structs/components/etc + scaffold world + other shit
- - [ ] Add ability to call native functions for system executions; can also stub out files. This allows us to defer logic/expressions/etc
- [ ] Add in comments - single + multiline
- [ ] Add in constants
- [ ] Add in default field values
- [ ] Add in unused warnings
- [ ] Add ability to define systems + psuedocode for what it does (use validated shit for reads/writes/name, then use psuedocode for blocking out execution)?
- [ ] Add LSP/syntax highlighting/go to source

Misc ideas

## Phase 2 — Language improvements

- [ ] Single-line and multiline comments.
- [ ] Floating-point types.
- [ ] Arrays and collections.
- [ ] Default field values.
- [ ] Constants.
- [ ] Unused declaration warnings.

## Phase 3 — Entities and prefabs

- [ ] Entity declarations.
- [ ] Component initialization.
- [ ] Entity references.
- [ ] Reusable prefab definitions.
- [ ] Prefab validation and lowering.

## Phase 4 — Code generation

- [ ] Define the compilation target.
- [ ] Generate struct and component definitions.
- [ ] Generate system interfaces.
- [ ] Generate ECS initialization.
- [ ] Generate parallel execution scheduling.

## Phase 5 — Executable logic

- [ ] Expressions and operators.
- [ ] Component field access.
- [ ] Assignments and control flow.
- [ ] Type checking.
- [ ] Enforce declared read/write permissions.
