import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { App } from "../../App";
import type { Answer, Diagnostic, FileText, ProjectChanged, Problems } from "../../backend";
import { fixtureBackend, recorded } from "../../backend/fixture";
import type { FixtureBackend, Situation } from "../../backend/fixture";
import { StudioProvider, useStudio } from "../../state/studio";
import { around, caretPad, groupByFile, linesOf, paragraphs, placeOf } from "./model";
import { ProblemsScreen } from "./ProblemsScreen";

/** Open the project and go to Problems. `prepare` may change what the backend answers. */
async function openProblems(situation: Situation = "clean", prepare?: (backend: FixtureBackend) => void) {
  const backend = fixtureBackend({ delay: 0, situation });
  prepare?.(backend);
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /river-town/ }));
  const rail = await screen.findByRole("navigation", { name: "Areas" });
  fireEvent.click(within(rail).getByRole("button", { name: /Problems/ }));
  // The screen's own region: the rail and the line at the foot say some of the same words.
  return { backend, view: screen.getByRole("region", { name: "Problems" }) };
}

const detail = () => screen.getByRole("region", { name: "The selected problem" });
const options = () => screen.getAllByRole("option");
const selectedAt = () => options().findIndex((option) => option.getAttribute("aria-selected") === "true");
const markedLine = () => detail().querySelector("[data-marked]");

/** Lets a test send the screen a change of its own making. */
function changes(backend: FixtureBackend) {
  const listeners = new Set<(change: ProjectChanged) => void>();
  const listen = backend.onProjectChanged.bind(backend);
  backend.onProjectChanged = (listener) => {
    listeners.add(listener);
    const stop = listen(listener);
    return () => {
      listeners.delete(listener);
      stop();
    };
  };
  return (problems: Answer<Problems>) =>
    act(() => {
      for (const listener of listeners) listener({ files: ["scenes/valley.toml"], problems, took_ms: 12 });
    });
}

function answerWith(diagnostics: Diagnostic[]): Answer<Problems> {
  const severity = (wanted: string) => diagnostics.filter((diagnostic) => diagnostic.severity === wanted).length;
  return {
    status: "ok",
    value: {
      ok: severity("error") === 0,
      errors: severity("error"),
      warnings: severity("warning"),
      diagnostics,
      contents: [],
      took_ms: 7.2,
    },
  };
}

function problem(over: Partial<Diagnostic>): Diagnostic {
  return {
    code: "X0001",
    severity: "error",
    message: "something is off",
    file: "scenes/valley.toml",
    line: 3,
    column: 1,
    hint: null,
    notes: [],
    ...over,
  };
}

function recordedMistakes(): Diagnostic[] {
  const answer = recorded<Answer<Problems>>("problems.mistake");
  if (answer.status !== "ok") throw new Error("the recorded answer is not ok");
  return answer.value.diagnostics;
}

/** The screen's header: its title, the claim, then the proof. */
const header = (view: HTMLElement) => view.querySelector("header")!;

describe("what an agent is told the producer is looking at", () => {
  it("is the problem shown selected, from the first one to the one clicked", async () => {
    const { backend } = await openProblems("mistake");
    await waitFor(() => expect(backend.looked()?.area).toBe("problems"));
    const shown = () => backend.looked()?.problem;
    await waitFor(() => expect(shown()).not.toBeNull());
    const first = shown();
    fireEvent.click(options()[1]!);
    await waitFor(() => expect(shown()).not.toEqual(first));
    expect(options()[1]!.getAttribute("aria-selected")).toBe("true");
    expect(shown()?.code).toMatch(/^[EW]\d{4}$/);
  });
});

describe("a project with nothing wrong", () => {
  it("says so, with how long the check took and what it looked at", async () => {
    const { view } = await openProblems("clean");
    await within(view).findByText("Checked:");
    expect(header(view)).toHaveTextContent("ProblemsNo problemschecked in 5.4 ms");
    const groups = [...view.querySelectorAll("summary")].map((summary) => summary.textContent);
    expect(groups).toEqual(["3 scenes", "10 prefabs", "7 playtests"]);
    expect(within(view).queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("lists what is in a group when it is opened", async () => {
    const { view } = await openProblems("clean");
    const item = await within(view).findByText("tests/hamlet.toml");
    expect(item).not.toBeVisible();
    fireEvent.click(within(view).getByText("playtests"));
    await waitFor(() => expect(item).toBeVisible());
  });
});

describe("a project with a mistake", () => {
  it("lists every problem under its file, with code, message and line and column", async () => {
    const { view } = await openProblems("mistake");
    const group = await within(view).findByRole("group", { name: "scenes/valley.toml" });
    const rows = within(group).getAllByRole("option");
    expect(rows).toHaveLength(3);
    for (const [index, at] of ["313:10", "566:15", "574:15"].entries()) {
      expect(rows[index]).toHaveTextContent("error");
      expect(rows[index]).toHaveTextContent("E0201");
      expect(rows[index]).toHaveTextContent("unknown prefab `hause`");
      expect(rows[index]).toHaveTextContent(at);
      expect(rows[index]!.querySelector('[data-state="failed"]')).not.toBeNull();
    }
    expect(header(view)).toHaveTextContent("Problems3 errors0 warnings · checked in 5.6 ms");
  });

  it("shows the selected problem: hint, meaning and the marked line of the file", async () => {
    await openProblems("mistake");
    await screen.findByRole("listbox");
    expect(selectedAt()).toBe(0);
    await waitFor(() => expect(markedLine()).toHaveTextContent('prefab = "hause"'));
    expect(markedLine()).toHaveTextContent("313");

    fireEvent.click(options()[1]!);
    expect(selectedAt()).toBe(1);
    expect(detail()).toHaveTextContent("scenes/valley.toml:566:15");
    expect(within(detail()).getByRole("region", { name: "Hint from the engine" })).toHaveTextContent("did you mean `house`?");
    await waitFor(() => expect(detail()).toHaveTextContent("Unknown prefab"));
    expect(detail()).toHaveTextContent("Fix: create the prefab file");
    await waitFor(() => expect(markedLine()).toHaveTextContent('from_prefab = "hause"'));
    expect(markedLine()).toHaveTextContent("marked line");
    // The caret stands under column 15.
    expect(detail().querySelector("[data-caret]")!.parentElement!.textContent).toBe(`${" ".repeat(14)}^`);
    // Eight lines on each side.
    expect(detail().querySelectorAll("[data-line]")).toHaveLength(17);
    expect(detail().querySelector("[data-line]")).toHaveAttribute("data-line", "558");
  });

  it("shows the whole file on request, and less again", async () => {
    await openProblems("mistake");
    const file = recorded<Answer<FileText>>("file.scenes-valley");
    if (file.status !== "ok") throw new Error("the recorded file is not ok");
    fireEvent.click(await screen.findByRole("button", { name: "Show the whole file" }));
    expect(detail().querySelectorAll("[data-line]")).toHaveLength(linesOf(file.value.text).length);
    fireEvent.click(screen.getByRole("button", { name: "Show less of the file" }));
    expect(detail().querySelectorAll("[data-line]")).toHaveLength(17);
  });

  it("asks what a code means once, however often it is looked at", async () => {
    let explain!: ReturnType<typeof vi.spyOn>;
    const { backend } = await openProblems("mistake", (backend) => {
      explain = vi.spyOn(backend, "explain");
    });
    await waitFor(() => expect(detail()).toHaveTextContent("Unknown prefab"));
    fireEvent.click(options()[1]!);
    fireEvent.click(options()[2]!);
    // Also across a time with nothing wrong.
    act(() => backend.change("clean"));
    await screen.findByText("Checked:");
    act(() => backend.change("mistake"));
    await waitFor(() => expect(detail()).toHaveTextContent("Unknown prefab"));
    expect(explain).toHaveBeenCalledTimes(1);
  });

  it("moves the selection with the arrows, Home and End", async () => {
    await openProblems("mistake");
    await screen.findByRole("listbox");
    // One row is in the tab order; the others are reached from it.
    expect(options().map((option) => option.tabIndex)).toEqual([0, -1, -1]);
    options()[0]!.focus();

    const press = (key: string) => fireEvent.keyDown(document.activeElement!, { key });
    press("ArrowDown");
    expect(selectedAt()).toBe(1);
    expect(options()[1]).toHaveFocus();
    expect(detail()).toHaveTextContent("scenes/valley.toml:566:15");
    press("ArrowDown");
    press("ArrowDown");
    expect(selectedAt()).toBe(2);
    press("ArrowUp");
    expect(selectedAt()).toBe(1);
    press("Home");
    expect(selectedAt()).toBe(0);
    press("End");
    expect(selectedAt()).toBe(2);
    expect(options().map((option) => option.tabIndex)).toEqual([-1, -1, 0]);
  });
});

describe("when the files change", () => {
  it("adds and removes the problems without being asked", async () => {
    const { backend, view } = await openProblems("clean");
    await within(view).findByText("Checked:");

    act(() => backend.change("mistake"));
    expect(options()).toHaveLength(3);
    expect(header(view)).toHaveTextContent("3 errors0 warnings");
    // New since the last change: each marks itself.
    expect(options().filter((option) => option.dataset.new)).toHaveLength(3);

    act(() => backend.change("mistake"));
    expect(options().filter((option) => option.dataset.new)).toHaveLength(0);

    act(() => backend.change("clean"));
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "The selected problem" })).not.toBeInTheDocument();
    expect(header(view)).toHaveTextContent("ProblemsNo problemschecked in 5.4 ms");
  });

  it("does not mark problems that were there when the screen opened", async () => {
    await openProblems("mistake");
    await screen.findByRole("listbox");
    expect(options().filter((option) => option.dataset.new)).toHaveLength(0);
  });

  it("keeps the selection on the same problem, and otherwise takes the first", async () => {
    let send!: ReturnType<typeof changes>;
    await openProblems("mistake", (backend) => {
      send = changes(backend);
    });
    await screen.findByRole("listbox");
    const [first, second, third] = recordedMistakes();
    fireEvent.click(options()[1]!);

    // Still there, now second of two.
    send(answerWith([problem({}), second!]));
    expect(selectedAt()).toBe(1);
    expect(detail()).toHaveTextContent("scenes/valley.toml:566:15");

    // Gone: the first of what is left.
    send(answerWith([first!, third!]));
    expect(selectedAt()).toBe(0);
    expect(detail()).toHaveTextContent("scenes/valley.toml:313:10");
    expect(detail()).not.toHaveTextContent(":566:");
  });

  it("reads the file again", async () => {
    let readFile!: ReturnType<typeof vi.spyOn>;
    const { backend } = await openProblems("mistake", (backend) => {
      readFile = vi.spyOn(backend, "readFile");
    });
    await waitFor(() => expect(markedLine()).not.toBeNull());
    expect(readFile).toHaveBeenCalledTimes(1);
    act(() => backend.change("mistake"));
    await waitFor(() => expect(readFile).toHaveBeenCalledTimes(2));
    expect(readFile).toHaveBeenLastCalledWith("scenes/valley.toml");
  });
});

describe("answers that are not a list", () => {
  it("says a failed check in words", async () => {
    const { view } = await openProblems("clean", (backend) => {
      backend.problems = () => Promise.resolve(recorded<Answer<Problems>>("answer.failed"));
    });
    const failure = recorded<Answer<Problems>>("answer.failed");
    if (failure.status !== "failed") throw new Error("expected a recorded failure");
    await within(view).findByText(failure.error.message);
    expect(view).toHaveTextContent("Failed");
    expect(view).toHaveTextContent("Choose the engine's program in Settings.");
    expect(view).not.toHaveTextContent("No problems");
  });

  it("says an unanswered check in words", async () => {
    const { view } = await openProblems("clean", (backend) => {
      backend.problems = () => Promise.resolve(recorded<Answer<Problems>>("answer.unanswered"));
    });
    await within(view).findByText("This way to build cannot show a game running.");
    expect(view).not.toHaveTextContent("No problems");
  });

  it("does not say 'No problems' for a check that did not pass and listed nothing", async () => {
    let send!: ReturnType<typeof changes>;
    const { view } = await openProblems("clean", (backend) => {
      send = changes(backend);
    });
    await within(view).findByText("Checked:");
    const answer = answerWith([]);
    if (answer.status === "ok") answer.value.ok = false;
    send(answer);
    expect(view).toHaveTextContent("The check did not pass");
    expect(view).not.toHaveTextContent("No problems");
  });
});

describe("whatever the engine gives", () => {
  it("shows warnings and notes, problems of the whole project, and what it cannot explain or read", async () => {
    let send!: ReturnType<typeof changes>;
    const { view } = await openProblems("clean", (backend) => {
      send = changes(backend);
    });
    await within(view).findByText("Checked:");
    send(
      answerWith([
        problem({ severity: "warning", code: "W0007", message: "a loose end", file: null, line: null, column: null }),
        problem({ severity: "note", code: "N0001", message: "one more thing", column: null, notes: ["first note", "second note"] }),
      ]),
    );
    expect(header(view)).toHaveTextContent("Problems1 warning1 note · checked in 7.2 ms");

    const project = screen.getByRole("group", { name: "The project" });
    expect(within(project).getByRole("option")).toHaveTextContent("warning");
    expect(project.querySelector('[data-state="waiting"]')).not.toBeNull();
    expect(detail()).toHaveTextContent("This problem names no file.");
    expect(within(detail()).queryByRole("region", { name: "The place" })).not.toBeInTheDocument();
    expect(within(detail()).queryByRole("region", { name: "Hint from the engine" })).not.toBeInTheDocument();
    await waitFor(() => expect(detail()).toHaveTextContent("No explanation. The recorded answers have no explanation of W0007."));

    const other = options()[1]!;
    expect(other.querySelector('[data-state="not_yet"]')).not.toBeNull();
    expect(other).toHaveTextContent("line 3");
    fireEvent.click(other);
    expect(within(detail()).getByRole("region", { name: "Notes" })).toHaveTextContent("first notesecond note");
    await waitFor(() => expect(markedLine()).not.toBeNull());
    expect(detail().querySelector("[data-caret]")).toBeNull();
  });

  it("says so when the file cannot be read", async () => {
    await openProblems("mistake", (backend) => {
      backend.readFile = () => Promise.reject(new Error("the disk said no"));
    });
    await waitFor(() => expect(detail()).toHaveTextContent("The file was not read the disk said no"));
  });
});

describe("opened from somewhere else", () => {
  function Elsewhere() {
    const studio = useStudio();
    return (
      <>
        <button onClick={() => void studio.open("k1")}>open</button>
        <button onClick={() => studio.go("problems", { index: 2 })}>to the third</button>
        <button onClick={() => studio.go("world")}>away</button>
        <button onClick={() => studio.go("problems")}>back</button>
        {studio.project && studio.area === "problems" && <ProblemsScreen />}
      </>
    );
  }

  it("selects the problem it was pointed at, once", async () => {
    render(
      <StudioProvider backend={fixtureBackend({ delay: 0, situation: "mistake" })}>
        <Elsewhere />
      </StudioProvider>,
    );
    await act(async () => screen.getByText("open").click());
    fireEvent.click(screen.getByText("to the third"));
    await waitFor(() => expect(selectedAt()).toBe(2));

    fireEvent.click(options()[0]!);
    fireEvent.click(screen.getByText("away"));
    fireEvent.click(screen.getByText("back"));
    expect(selectedAt()).toBe(0);

    fireEvent.click(screen.getByText("to the third"));
    await waitFor(() => expect(selectedAt()).toBe(2));
  });
});

describe("the list's arithmetic", () => {
  it("gathers by file in the engine's order and keeps its own count of each problem", () => {
    const groups = groupByFile([
      problem({ file: "b" }),
      problem({ file: null }),
      problem({ file: "a" }),
      problem({ file: "b", column: 9 }),
    ]);
    expect(groups.map((group) => group.file)).toEqual(["b", null, "a"]);
    expect(groups[0]!.entries.map((entry) => entry.index)).toEqual([0, 3]);
    // Alike in code, file, line and message: still two keys.
    expect(new Set(groups[0]!.entries.map((entry) => entry.key)).size).toBe(2);
  });

  it("writes a place with only what was given", () => {
    expect(placeOf(problem({}))).toBe("scenes/valley.toml:3:1");
    expect(placeOf(problem({ column: null }))).toBe("scenes/valley.toml:3");
    expect(placeOf(problem({ line: null }))).toBe("scenes/valley.toml");
    expect(placeOf(problem({ file: null }))).toBeNull();
  });

  it("stays inside the file and under the column", () => {
    expect(linesOf("a\r\nb\n")).toEqual(["a", "b"]);
    expect(around(2, 100)).toEqual([1, 10]);
    expect(around(99, 100)).toEqual([91, 100]);
    expect(around(500, 100)).toEqual([92, 100]);
    expect(around(null, 100)).toEqual([1, 17]);
    expect(caretPad("\tab", 3)).toBe("\t ");
    expect(caretPad("ab", 5)).toBe("    ");
    // A character outside the basic plane is one column, not two.
    expect(caretPad("\u{1F3E0}x", 2)).toBe(" ");
  });
});

describe("the engine's text as paragraphs", () => {
  it("joins the engine's own line breaks inside a paragraph, and keeps every word in its order", () => {
    const explanation = recorded<Answer<{ text: string }>>("explain.E0201");
    if (explanation.status !== "ok") throw new Error("expected a recorded explanation");
    const text = explanation.value.text;
    const shown = paragraphs(text);
    expect(shown.split(/\s+/)).toEqual(text.split(/\s+/));
    // Paragraphs stay apart; no paragraph is broken inside.
    expect(shown.split("\n\n").length).toBe(text.split("\n\n").length);
    for (const paragraph of shown.split("\n\n")) expect(paragraph).not.toContain("\n");
  });

  it("keeps lists, indented lines and blank lines as they are", () => {
    expect(paragraphs("Two ways:\n- first\n- second\n\n  code here\nand more\ntext")).toBe(
      "Two ways:\n- first\n- second\n\n  code here\nand more text",
    );
  });
});
