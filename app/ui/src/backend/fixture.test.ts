// The recorded answers are the contract with the core. These tests read every
// one of them the way the screens do, so a change to the contract that the
// screens' types do not know fails here.

import { describe, expect, it } from "vitest";

import { fixtureBackend, recorded, recordedNames } from "./fixture";
import type {
  Answer,
  Changes,
  Diagnostic,
  EnginePage,
  FileSides,
  KnownProject,
  MoveOutcome,
  Picture,
  Playtests,
  Problems,
  Project,
  ProjectChanged,
  ReportDraft,
  Studio,
  World,
} from "./types";

function value<T>(answer: Answer<T>): T {
  if (answer.status !== "ok") throw new Error(`expected an answer, got ${answer.status}`);
  return answer.value;
}

function isDiagnostic(d: Diagnostic): boolean {
  return (
    typeof d.code === "string" &&
    ["error", "warning", "note"].includes(d.severity) &&
    typeof d.message === "string" &&
    Array.isArray(d.notes)
  );
}

describe("the recorded answers", () => {
  it("are all there", () => {
    expect(recordedNames().sort()).toEqual(
      [
        "agents",
        "agents.none",
        "answer.failed",
        "answer.unanswered",
        "engine",
        "conversation.failed",
        "conversation.waiting",
        "changes.clean",
        "changes.mistake",
        "changes.repaint",
        "changes.review",
        "explain.E0201",
        "file.scenes-valley",
        "known-projects",
        "move.failed",
        "move.ok",
        "picture.hamlet",
        "playtests.fail",
        "playtests.mistake",
        "playtests.pass",
        "playtests.review",
        "problems.clean",
        "problems.mistake",
        "project-changed.mistake",
        "project",
        "report-draft",
        "report-sent",
        "sides.notes",
        "sides.prefabs-house",
        "sides.scenes-valley",
        "sides.tests-catalog",
        "sides.tests-refs-hamlet",
        "studio",
        "world.hamlet",
      ].sort(),
    );
  });

  it("say what the studio is and which engine it found", () => {
    const studio = recorded<Studio>("studio");
    expect(studio.name).toBe("GameStudio16x");
    expect(value(studio.ways[0]!.engine).version).toMatch(/^\d+\.\d+\.\d+/);
    expect(recorded<KnownProject[]>("known-projects").some((project) => !project.present)).toBe(true);
  });

  it("open a project that can fill the way's five areas, and Agent and Changes, the studio's own", () => {
    const project = value(recorded<Answer<Project>>("project"));
    expect(project.areas).toEqual(["live", "problems", "playtests", "world", "engine", "agent", "changes"]);
  });

  it("hold an engine page, a report waiting and the two ends of a move", () => {
    const page = value(recorded<Answer<EnginePage>>("engine"));
    expect(page.newer?.fixes_here).toEqual(["l-0001"]);
    expect(page.workarounds[0]?.places[0]).toMatchObject({ file: "scenes/rules.toml", begin: 5, end: 8 });
    expect(page.in_studio.map((workaround) => workaround.id)).toEqual(["s-0001"]);
    const draft = value(recorded<Answer<ReportDraft>>("report-draft"));
    expect(page.waiting).toEqual([draft]);
    expect(draft).toMatchObject({ codes: ["E0103"], leaks: [], stops: [], signed: false });
    expect(draft.characters).toBe([...draft.body].length);
    expect(value(recorded<Answer<MoveOutcome>>("move.ok"))).toMatchObject({ ok: true, removed: [], kept: [{ id: "l-0001" }] });
    expect(value(recorded<Answer<MoveOutcome>>("move.failed"))).toMatchObject({ ok: false, failed_at: 4, restored: true });
  });

  it("hold what changed since the first open, by the request during which it changed", () => {
    const clean = value(recorded<Answer<Changes>>("changes.clean"));
    expect(clean.groups).toEqual([]);
    expect(clean.accepted).toMatchObject({ id: "1", kind: "first_open", files: 27 });

    const review = value(recorded<Answer<Changes>>("changes.review"));
    expect(review.accepted.id).toBe("1");
    const [asked, byHand] = review.groups;
    expect(asked?.request?.words).toMatch(/magenta/);
    expect(asked?.files.map((file) => `${file.change} ${file.kind} ${file.path}`)).toEqual([
      "changed text prefabs/house.toml",
      "removed text tests/catalog.toml",
      "changed picture tests/refs/hamlet.png",
    ]);
    expect(asked?.to_ms).not.toBeNull();
    expect(value(asked!.before!)).toMatchObject({ passed: 7, failed: 0 });
    expect(value(asked!.after!)).toMatchObject({ passed: 4, failed: 2 });
    expect(byHand).toMatchObject({ request: null, known: true, to_ms: null, after: null });
    expect(byHand?.files.map((file) => file.path)).toEqual(["notes.md"]);
    // A file's version is opaque, and absent for a removed one.
    expect(asked?.files.map((file) => file.version === null)).toEqual([false, true, false]);

    for (const situation of ["mistake", "repaint"]) {
      const changes = value(recorded<Answer<Changes>>(`changes.${situation}`));
      expect(changes.groups).toHaveLength(1);
      expect(changes.groups[0]).toMatchObject({ request: null, known: true });
    }
  });

  it("hold both sides of each changed file", () => {
    const house = value(recorded<Answer<FileSides>>("sides.prefabs-house"));
    if (house.sides.kind !== "text") throw new Error("text");
    const marked = house.sides.lines.filter((line) => line.change !== "same");
    expect(marked.map((line) => `${line.change} ${line.text}`)).toEqual(['removed color = "#e8d8b0"', 'added color = "#ff00ff"']);
    const hamlet = value(recorded<Answer<FileSides>>("sides.tests-refs-hamlet"));
    expect(hamlet.sides).toEqual({
      kind: "picture",
      before: { store: "snapshot", path: "1/tests/refs/hamlet.png" },
      after: { store: "project", path: "tests/refs/hamlet.png" },
    });
    const removed = value(recorded<Answer<FileSides>>("sides.tests-catalog"));
    if (removed.sides.kind !== "text") throw new Error("text");
    expect(removed.sides.lines.every((line) => line.change === "removed" && line.after === null)).toBe(true);
  });

  it("hold a clean project and one with a mistake", () => {
    const clean = value(recorded<Answer<Problems>>("problems.clean"));
    expect(clean).toMatchObject({ ok: true, errors: 0, diagnostics: [] });
    expect(clean.contents.map((group) => group.label)).toEqual(["scenes", "prefabs", "playtests"]);

    const mistake = value(recorded<Answer<Problems>>("problems.mistake"));
    expect(mistake.ok).toBe(false);
    expect(mistake.errors).toBe(mistake.diagnostics.length);
    expect(mistake.diagnostics.every(isDiagnostic)).toBe(true);
    expect(mistake.diagnostics[0]).toMatchObject({ file: "scenes/valley.toml", hint: expect.any(String) });

    const changed = recorded<ProjectChanged>("project-changed.mistake");
    expect(changed.files).toEqual(["scenes/valley.toml"]);
    expect(value(changed.problems).errors).toBe(mistake.errors);
  });

  it("hold playtests that pass and playtests that fail with their pictures", () => {
    const pass = value(recorded<Answer<Playtests>>("playtests.pass"));
    expect(pass).toMatchObject({ ok: true, passed: 7, failed: 0 });
    expect(pass.playtests.every((playtest) => /^[0-9a-f]{16}$/.test(playtest.state_hash ?? ""))).toBe(true);

    const fail = value(recorded<Answer<Playtests>>("playtests.fail"));
    expect(fail.failed).toBeGreaterThan(0);
    const differing = fail.playtests.flatMap((playtest) => playtest.pictures).filter((picture) => picture.status === "mismatch");
    expect(differing.length).toBeGreaterThan(0);
    for (const picture of differing) {
      expect(picture.actual).not.toBeNull();
      expect(picture.difference).not.toBeNull();
      expect(picture.diff_pixels).toBeGreaterThan(picture.allowed_diff_pixels);
    }
    expect(fail.playtests.filter((playtest) => !playtest.ok).every((playtest) => playtest.diagnostics.length > 0)).toBe(true);

    // A mistake in a scene stops the playtests that use it from loading.
    const broken = value(recorded<Answer<Playtests>>("playtests.mistake"));
    expect(broken.failed).toBeGreaterThan(0);
    expect(broken.diagnostics.every(isDiagnostic)).toBe(true);
    const unloaded = broken.playtests.filter((playtest) => !playtest.loaded);
    expect(unloaded.length).toBe(broken.failed);
    expect(unloaded.every((playtest) => playtest.state_hash === null)).toBe(true);
  });

  it("hold the world at a frame and a picture of it that agree on the entities", () => {
    const world = value(recorded<Answer<World>>("world.hamlet"));
    const picture = value(recorded<Answer<Picture>>("picture.hamlet"));
    expect(world.frame).toBe(picture.frame);
    expect(world.state_hash).toBe(picture.state_hash);
    const ids = new Set(world.entities.map((entity) => entity.id));
    expect(ids.size).toBe(world.entities.length);
    expect(picture.regions.every((region) => ids.has(region.entity) && region.rect.length === 4)).toBe(true);
    expect(world.events.filter((event) => event.entity !== null).every((event) => ids.has(event.entity!))).toBe(true);
  });
});

describe("the backend of recorded answers", () => {
  it("moves between the situations as if files had changed", async () => {
    const backend = fixtureBackend({ delay: 0 });
    await backend.openProject("k1");
    expect(value(await backend.problems()).errors).toBe(0);

    const seen: ProjectChanged[] = [];
    const stop = backend.onProjectChanged((change) => seen.push(change));
    backend.change("mistake");
    expect(seen).toHaveLength(1);
    expect(value(seen[0]!.problems).errors).toBe(3);
    expect(value(await backend.problems()).errors).toBe(3);

    backend.change("repaint");
    expect(value(await backend.problems()).errors).toBe(0);
    expect(value(await backend.playtests()).failed).toBe(4);
    stop();
    backend.change("clean");
    expect(seen).toHaveLength(2);
  });

  it("gives every picture the answers name", async () => {
    const backend = fixtureBackend({ delay: 0, situation: "repaint" });
    await backend.openProject("k1");
    const playtests = value(await backend.playtests());
    const refs = playtests.playtests.flatMap((playtest) => playtest.pictures).flatMap((p) => [p.reference, p.actual, p.difference]);
    for (const ref of refs) {
      if (ref) expect(await backend.image(ref), ref.path).not.toBeNull();
    }
    const hamletEnd = { playtest: "tests/hamlet.toml", scene: null, frame: null };
    expect(await backend.image(value(await backend.picture(hamletEnd)).image)).not.toBeNull();
    expect(await backend.image({ store: "project", path: "../outside.png" })).toBeNull();
  });

  it("gives the pictures of both sides, from the snapshots and from the review", async () => {
    const backend = fixtureBackend({ delay: 0, situation: "review" });
    await backend.openProject("k1");
    const changes = value(await backend.changes());
    const refs = changes.groups
      .flatMap((group) => [group.before, group.after])
      .flatMap((answer) => (answer?.status === "ok" ? answer.value.playtests : []))
      .flatMap((playtest) => playtest.pictures)
      .flatMap((check) => [check.reference, check.actual, check.difference]);
    for (const ref of refs) {
      if (ref) expect(await backend.image(ref), `${ref.store}/${ref.path}`).not.toBeNull();
    }
    const hamlet = value(await backend.fileSides("tests/refs/hamlet.png"));
    if (hamlet.sides.kind !== "picture") throw new Error("picture");
    const before = await backend.image(hamlet.sides.before!);
    const after = await backend.image(hamlet.sides.after!);
    expect(before?.url).not.toBe(after?.url);
    // The same path in the clean project is the picture as accepted.
    backend.change("clean");
    expect((await backend.image({ store: "project", path: "tests/refs/hamlet.png" }))?.url).toBe(before?.url);
  });

  it("accepts and rejects as if files were put back", async () => {
    const backend = fixtureBackend({ delay: 0, situation: "review" });
    await backend.openProject("k1");
    const seen: ProjectChanged[] = [];
    backend.onProjectChanged((change) => seen.push(change));
    const [asked, byHand] = value(await backend.changes()).groups;
    const accepted = value(await backend.accept(byHand!.files.map((file) => ({ path: file.path, version: file.version }))));
    expect(accepted).toMatchObject({ done: ["notes.md"], snapshot: { kind: "accepted_in_part" } });
    const stale = value(await backend.reject([{ path: "prefabs/house.toml", version: "seen before" }]));
    expect(stale.left[0]?.reason).toMatch(/changed again/);
    const rejected = value(await backend.reject(asked!.files.map((file) => ({ path: file.path, version: file.version }))));
    expect(rejected.done).toEqual(["prefabs/house.toml", "tests/catalog.toml", "tests/refs/hamlet.png"]);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(backend.situation()).toBe("clean");
    expect(seen.length).toBe(1);
    expect(value(await backend.changes()).groups).toEqual([]);
  });

  it("answers the world and its picture for the recorded moment only", async () => {
    const backend = fixtureBackend({ delay: 0 });
    await backend.openProject("k1");
    const hamlet = { playtest: "tests/hamlet.toml", scene: null, frame: null };
    for (const moment of [hamlet, { ...hamlet, frame: 71 }, { ...hamlet, scene: "scenes/valley.toml" }]) {
      expect(value(await backend.world(moment)).playtest).toBe("tests/hamlet.toml");
      expect(value(await backend.picture(moment)).frame).toBe(71);
    }
    for (const moment of [
      { playtest: null, scene: null, frame: null },
      { playtest: "tests/town.toml", scene: null, frame: null },
      { ...hamlet, frame: 70 },
      { ...hamlet, scene: "scenes/rules.toml" },
    ]) {
      const refused = { status: "unanswered", reason: expect.stringContaining("frame 71 of tests/hamlet.toml") };
      expect(await backend.world(moment), JSON.stringify(moment)).toMatchObject(refused);
      expect(await backend.picture(moment), JSON.stringify(moment)).toMatchObject(refused);
    }
  });

  it("gives a replay the address the player reads", async () => {
    const backend = fixtureBackend({ delay: 0, liveUrl: "http://127.0.0.1:4412/?renderer=cpu" });
    const address = async (playtest: string | null, pause_at: number | null) =>
      new URL(value(await backend.live({ playtest, pause_at })).url).search;
    expect(await address(null, null)).toBe("?renderer=cpu");
    expect(await address("tests/hamlet.toml", null)).toBe("?renderer=cpu&input=tests%2Fhamlet.toml");
    expect(await address("tests/hamlet.toml", 71)).toBe("?renderer=cpu&input=tests%2Fhamlet.toml&frames=71");
    // A frame belongs to a replay: the core ignores it without one, and so does this.
    expect(await address(null, 71)).toBe("?renderer=cpu");
  });

  it("does not open a project whose folder is gone, and says why", async () => {
    const answer = await fixtureBackend({ delay: 0 }).openProject("k3");
    expect(answer).toMatchObject({ status: "failed", error: { kind: "not_a_project" } });
  });
});
