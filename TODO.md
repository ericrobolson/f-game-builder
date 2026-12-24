Do this mainly by hand.

- [x] Add simple diagnostics
- [x] Add ability to define + parse structs
- [x] Validate duplicate fields on structs
- [x] Add validation of structs referencing other structs
- [x] Add in detecting recursive type definitions for structs
- [x] Refactor semantic validation
- [x] Add ability to define components
- [x] Add lowering of structs + components to dsl
- [ ] Define system syntaxt
- [ ] Parse system
- [ ] Register systems
- [ ] Validate systems & components & access
- [ ] Lower systems
- [ ] Lower dispatch ordering
- [ ] 
- [ ] Convert dispatch.json to a whitespace separated text file. Allow comments with // 
- [ ] Add ability to define systems + psuedocode for what it does (use validated shit for reads/writes/name, then use psuedocode for blocking out execution)
- [ ] Add validation of reads/writes on components + systems
- [ ] Add LSP/syntax highlighting/go to source




# Ideas
- Type system
  - Detect recursive struct definitions
  - Reject reserved type names
  - Add comments, floats, arrays, and lists
  - Convert parsed structs into resolved structs
- Compiler architecture
  - Extract semantic validation into separate modules
  - Introduce shared test fixtures
  - Separate parsing, validation, and compilation
- Components
  - Parse component declarations
  - Support tag components
  - Validate and resolve component fields
- Systems
  - Parse read/write declarations
  - Support multiline pseudocode
  - Validate component access
- Dispatch and scheduling
  - Replace dispatch.json with dispatch.fg
  - Validate system references
  - Generate parallel execution batches
  - Explain scheduling conflicts
- Compiled game representation
  - Introduce CompiledGame
  - Deterministic serialization
  - Content hashing and incremental compilation
- Developer tooling
  - CLI commands for checking, building, and inspecting
  - Watch mode and formatting
  - Dependency graph visualization
  - Zed syntax highlighting and LSP
- Entities and prefabs
  - Component initialization and default values
  - Prefab definitions
  - Scene and initial world state declarations
- Code generation
  - Generate Rust types and system signatures
  - Generate implementations from pseudocode
  - Generate tests and preserve manual implementations
- Runtime
  - Execute compiled systems
  - Deterministic simulation
  - Build a small example game
