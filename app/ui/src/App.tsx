import { lazy, Suspense, useEffect, useState } from "react";

import { connect } from "./backend";
import type { Backend } from "./backend";
import { Empty, State } from "./parts";
import { Home } from "./screens/home/Home";
import { Shell } from "./shell/Shell";
import { StudioProvider, useStudio } from "./state/studio";

// The acceptance run exists only inside the desktop app, and only does anything when the app
// was started for it (accept/Acceptance.tsx).
const Acceptance =
  "__TAURI_INTERNALS__" in window
    ? lazy(() => import("./accept/Acceptance").then((module) => ({ default: module.Acceptance })))
    : null;

function Window() {
  const studio = useStudio();
  return studio.project ? <Shell /> : <Home />;
}

export function App({ backend: given }: { backend?: Backend }) {
  const [backend, setBackend] = useState<Backend | null>(given ?? null);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    if (given) return;
    connect().then(setBackend, (error: unknown) => setFailure(error instanceof Error ? error.message : String(error)));
  }, [given]);

  if (failure) {
    return (
      <Empty title="GameStudio16x could not start" centered>
        <State state="failed">Failed</State>
        <p>{failure}</p>
      </Empty>
    );
  }
  if (!backend) return null;
  return (
    <StudioProvider backend={backend}>
      <Window />
      {Acceptance && (
        <Suspense fallback={null}>
          <Acceptance />
        </Suspense>
      )}
    </StudioProvider>
  );
}
