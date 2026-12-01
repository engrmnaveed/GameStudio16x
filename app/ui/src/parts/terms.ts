// The studio's own words, each with one plain sentence on what it is. A screen shows a word with
// its sentence the first time the word appears there (parts `Term`). These are the studio's
// words for what it shows, the same for any way to build; none is the engine's.

export const TERMS = {
  engine:
    "The separate program that runs, checks and draws a game. The studio asks it everything it shows; it is not part of the studio and is got from its own makers.",
  "way to build":
    "How a project is made and run: which engine reads its files. Each way needs its engine's program on this machine.",
  playtest:
    "A recorded run of the game: what is pressed at which frame, and what must be true at the end. The engine plays it without a window and says whether it passed.",
  "state hash":
    "A short code worked out from everything in the game at a playtest's last frame. If anything at all differs, the code differs, so the same code means the same game.",
  "reference picture":
    "A picture of the game at one frame, kept in the project as the right look. A playtest compares what the game draws now with it, pixel by pixel.",
  frame: "One step of the game. A playtest runs a number of frames; World shows the game as it is at one of them.",
  seed: "The number the game's chance starts from. The same seed gives the same run, every time.",
  bridge:
    "A small tool server the studio runs while a project is open, so that your agent can check, test and look at the game as the studio does, and see what you are looking at. Only programs on this machine can reach it.",
  workaround:
    "Lines in the project that get around something the engine cannot do yet, marked so that the studio can find them. When a newer engine can do it, the studio offers to take them out.",
  fingerprint:
    "A short code that names one limit of the engine, the same on every machine, so that the same limit is reported once.",
  "pointing at":
    "What you were looking at when you wrote, sent with your request so the agent knows what \"this\" is. You can leave it out.",
} as const;

export type TermName = keyof typeof TERMS;
