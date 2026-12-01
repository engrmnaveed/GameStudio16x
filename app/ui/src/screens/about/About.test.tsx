import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { App } from "../../App";
import { fixtureBackend } from "../../backend/fixture";

describe("About", () => {
  it("names the build, opens the studio's own pages by name, and says the notices are not there yet", async () => {
    const backend = fixtureBackend({ delay: 0 });
    backend.about = () => Promise.resolve({ version: "0.2.0", commit: "1890979abcde" });
    render(<App backend={backend} />);
    fireEvent.click(await screen.findByRole("button", { name: "About" }));
    const dialog = screen.getByRole("dialog", { name: "About GameStudio16x" });
    expect(await within(dialog).findByText("0.2.0")).toBeInTheDocument();
    expect(dialog).toHaveTextContent("1890979abcde");

    fireEvent.click(within(dialog).getByRole("button", { name: "Open the guide" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Open the releases" }));
    await screen.findByRole("dialog");
    expect(backend.pagesOpened()).toEqual(["guide", "releases"]);

    fireEvent.click(within(dialog).getByRole("button", { name: "Show the notices" }));
    expect(await within(dialog).findByText("Not there yet")).toBeInTheDocument();
    expect(dialog).toHaveTextContent("The recorded answers hold no third-party notices.");
  });

  it("shows the notices the app carries, and says when the build knows no commit", async () => {
    const backend = fixtureBackend({ delay: 0 });
    backend.notices = () => Promise.resolve({ status: "ok", value: "Inter\nSIL Open Font License 1.1" });
    render(<App backend={backend} />);
    fireEvent.click(await screen.findByRole("button", { name: "About" }));
    const dialog = screen.getByRole("dialog");
    expect(await within(dialog).findByText("not known for this build")).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Show the notices" }));
    expect(await within(dialog).findByLabelText("Third-party notices")).toHaveTextContent("SIL Open Font License 1.1");
  });

  it("keeps the focus until it is closed, and gives it back", async () => {
    render(<App backend={fixtureBackend({ delay: 0 })} />);
    const about = await screen.findByRole("button", { name: "About" });
    about.focus();
    fireEvent.click(about);
    const dialog = screen.getByRole("dialog");
    const close = within(dialog).getByRole("button", { name: "Close" });
    close.focus();
    fireEvent.keyDown(close, { key: "Tab" });
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(about).toHaveFocus();
  });
});
