# F-GAME-BUILDER

f-game-builder (`fgb`) is a deterministic tool for defining a game using the entity-component-system (ECS) model. Describe your data and system access in `.fg` files, then validate the project and inspect which systems can run together.

## CLI

With Rust and Cargo installed, run this from the repository root to install `fgb` on your Cargo binary path.

```sh
cargo install --path .
```

For local development, you can also use `cargo run -- <command>` from the repository root. For example, `cargo run -- help` shows the available commands.

### Quick start

Run these commands in an empty directory. They create a project with movement, health regeneration, and rendering.

```sh
# Initialize a new project
fgb init

# Add various data types
fgb add struct Vec2 -f "i32 x" -f "i32 y"
fgb add component Position -f "Vec2 point"
fgb add component Velocity -f "Vec2 delta"
fgb add component Health -f "i32 current" -f "i32 maximum"

# Add systems
fgb add system Movement -r Velocity -w Position -d "Update position."
fgb add system Regeneration -w Health
fgb add system Render -r Position,Health

# Schedule systems to run
fgb schedule Movement
fgb schedule Regeneration
fgb schedule Render

# Check the project builds
fgb check

# Inspect definitions or schedules
fgb inspect definitions
fgb inspect schedule
```

### Command reference

| Command | Purpose |
| --- | --- |
| `fgb help` | Show available commands. Use `fgb add system --help` for command-specific options. |
| `fgb init` | Create `_f-game-builder/` in the current directory and preserve existing project files. |
| `fgb add struct <name>` | Create a reusable data type in `structs/`. |
| `fgb add component <name>` | Create a component in `components/`. Omit fields for a marker component. |
| `fgb add system <name>` | Create a declaration in `systems/`. Scheduling is a separate step. |
| `fgb schedule <name>` | Append a declared system name to `dispatch.json`. Repeated names are allowed. |
| `fgb check` | Validate the project without changing files. Errors go to stderr and produce a nonzero exit code. |
| `fgb inspect definitions` | List registered names alphabetically, grouped by kind. |
| `fgb inspect schedule` | Show the ordered batches of systems that can run in parallel. |

`fgb build` is reserved for future artifact generation.

For structs and components, repeat `-f` or `--field` for each quoted `"Type name"` pair. For systems, use `-r` or `--reads` and `-w` or `--writes` with comma-separated component names. Use `-d` or `--description` for a description.

You can add definitions in any order and resolve missing references before running `fgb check`. The CLI rejects duplicate names within the same kind, even across files, and preserves existing files.

## Project files

You can also edit the files under `_f-game-builder/` directly. Each `.fg` file can contain multiple declarations of the kind assigned to its directory. End each field, system clause, and declaration with a semicolon.

### Structs

A struct groups reusable data. For example, `structs/Vec2.fg` defines a pair of coordinates that several components can share.

```c
struct Vec2 {
    i32 x;
    i32 y;
};
```

### Components

Components hold data attached to entities. The quick start creates the following declarations in `components/`.

```c
component Position {
    Vec2 point;
};

component Velocity {
    Vec2 delta;
};

component Health {
    i32 current;
    i32 maximum;
};
```

Struct and component fields can use declared structs, `EntityId` references, or the built-in types `bool`, `string`, `i8`, `i32`, `i64`, `u8`, `u32`, and `u64`. Neither can embed a component. Components have no methods. An empty declaration such as `component Dead {};` marks an entity without storing additional data.

### Systems

Systems declare which components they access. Each clause is optional and may appear once. Write access includes reading, so list a component in only one access list per system.

```c
system Movement {
    reads [Velocity];
    writes [Position];
    description "Update position.";
};

system Regeneration {
    writes [Health];
};

system Render {
    reads [Position, Health];
};
```

These declarations in `systems/` describe access for scheduling. Executable system logic is still planned.

### Dispatch

`dispatch.json` is an ordered JSON array of system names. Each entry represents one invocation, so repeating a name schedules another invocation.

```json
["Movement", "Regeneration", "Render"]
```

For this example, `fgb inspect schedule` prints the following batches.

```text
Execution schedule (2 batches)
  [ Movement Regeneration ]
  [ Render ]
```

Movement writes Position while Regeneration writes Health, so they can run together. Render reads both components and must wait for both writes to finish.
