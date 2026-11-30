import { Empty, State } from "../../parts";
import { Screen } from "../../shell/Shell";

/** The Playtests screen. Its place is here; the screen itself is being built. */
export function PlaytestsScreen() {
  return (
    <Screen title="Playtests">
      <Empty centered>
        <State state="not_yet">This screen is being built.</State>
      </Empty>
    </Screen>
  );
}
