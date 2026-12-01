//! The areas of the studio's layout.
//!
//! Every area has its place from the first version. An area is shown for a
//! project only when the project's way to build can fill it, or when the studio
//! itself fills it in a later release, in which case it says "not yet".

/// Play the game.
pub const LIVE: &str = "live";
/// Every diagnostic.
pub const PROBLEMS: &str = "problems";
/// Playtests, state hashes, picture differences.
pub const PLAYTESTS: &str = "playtests";
/// The world at a frame.
pub const WORLD: &str = "world";

/// The conversation with an agent. The studio fills it itself, in every project (0.2).
pub const AGENT: &str = "agent";
/// What changed since the producer accepted. The studio fills it for every project.
pub const CHANGES: &str = "changes";

/// Areas the studio fills itself in a later release. Shown as "not yet".
pub const ENGINE: &str = "engine";
pub const TIMELINE: &str = "timeline";

/// Areas the engine's plan will fill. Hidden until a project has something to put there.
pub const TEMPLATES: &str = "templates";
pub const BUDGETS: &str = "budgets";
pub const FILES: &str = "files";
pub const MAP: &str = "map";
pub const LOOK: &str = "look";
pub const CODE: &str = "code";

/// Every area, in the order the layout holds them.
pub const ALL: [&str; 14] = [
    LIVE, PROBLEMS, PLAYTESTS, WORLD, TIMELINE, AGENT, CHANGES, ENGINE, TEMPLATES, BUDGETS, FILES, MAP, LOOK,
    CODE,
];
