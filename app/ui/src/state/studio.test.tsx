// When the studio takes the core's word that the project's files changed.

import { act, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { App } from "../App";
import { fixtureBackend } from "../backend/fixture";

describe("a change of the project's files", () => {
  it("shows when the core reports it straight after the project opens", async () => {
    const backend = fixtureBackend({ delay: 0 });
    const ask = backend.problems;
    let first = true;
    // The first question about problems is answered for the files as they were when asked (clean),
    // and a change (a mistake) is reported before that answer arrives: no effect of the screens has
    // run yet at that moment.
    backend.problems = () => {
      const answer = ask();
      if (first) {
        first = false;
        backend.change("mistake");
      }
      return answer;
    };
    render(<App backend={backend} />);
    (await screen.findByRole("button", { name: /river-town/ })).click();
    const foot = await screen.findByRole("contentinfo", { name: "The project now" });
    await waitFor(() => expect(foot).toHaveTextContent("3 errors"));
    expect(foot).toHaveTextContent("scenes/valley.toml");
    // The older answer, which arrives after, does not take its place.
    await act(() => new Promise((done) => setTimeout(done, 30)));
    expect(foot).toHaveTextContent("3 errors");
  });

  it("is left alone while no project is open", async () => {
    const backend = fixtureBackend({ delay: 0 });
    render(<App backend={backend} />);
    await screen.findByRole("button", { name: /river-town/ });
    act(() => backend.change("mistake"));
    (await screen.findByRole("button", { name: /river-town/ })).click();
    const foot = await screen.findByRole("contentinfo", { name: "The project now" });
    // What the project shows is what was asked when it opened, not a change reported before.
    await waitFor(() => expect(foot).toHaveTextContent("3 errors"));
    expect(foot).not.toHaveTextContent("Last change");
  });
});
