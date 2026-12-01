// The recorded answers are the contract with the core. These tests read every
// one of them the way the screens do, so a change to the contract that the
// screens' types do not know fails here.

import { describe, expect, it } from "vitest";

import { fixtureBackend, recorded, recordedNames } from "./fixture";
import type {
  Answer,
  Diagnostic,
  EnginePage,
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
        "answer.failed",
        "answer.unanswered",
        "engine",
        "explain.E0201",
        "file.scenes-valley",
        "known-projects",
        "move.failed",
        "move.ok",
        "picture.hamlet",
        "playtests.fail",
        "playtests.mistake",
        "playtests.pass",
        "problems.clean",
        "problems.mistake",
        "project-changed.mistake",
        "project",
        "report-draft",
        "report-sent",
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

  it("open a project that can fill five areas", () => {
    const project = value(recorded<Answer<Project>>("project"));
    expect(project.areas).toEqual(["live", "problems", "playtests", "world", "engine"]);
  });

  it("hold an engine page, a report waiting and the two ends of a move", () => {
    const page = value(recorded<Answer<EnginePage>>("engine"));
    expect(page.newer?.fixes_here).toEqual(["w-0001"]);
    expect(page.workarounds[0]?.places[0]).toMatchObject({ file: "scenes/rules.toml", begin: 5, end: 8 });
    expect(page.in_studio.map((workaround) => workaround.id)).toEqual(["s-0001"]);
    const draft = value(recorded<Answer<ReportDraft>>("report-draft"));
    expect(page.waiting).toEqual([draft]);
    expect(draft).toMatchObject({ codes: ["E0103"], leaks: [], stops: [], signed: false });
    expect(draft.characters).toBe([...draft.body].length);
    expect(value(recorded<Answer<MoveOutcome>>("move.ok"))).toMatchObject({ ok: true, removed: ["w-0001"] });
    expect(value(recorded<Answer<MoveOutcome>>("move.failed"))).toMatchObject({ ok: false, failed_at: 4, restored: true });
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
    expect(await backend.image(value(await backend.picture({ playtest: null, scene: null, frame: null })).image)).not.toBeNull();
    expect(await backend.image({ store: "project", path: "../outside.png" })).toBeNull();
  });

  it("does not open a project whose folder is gone, and says why", async () => {
    const answer = await fixtureBackend({ delay: 0 }).openProject("k3");
    expect(answer).toMatchObject({ status: "failed", error: { kind: "not_a_project" } });
  });
});
