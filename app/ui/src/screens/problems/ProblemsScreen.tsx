import { Empty, State } from "../../parts";
import { Screen } from "../../shell/Shell";

/** The Problems screen. Its place is here; the screen itself is being built. */
export function ProblemsScreen() {
  return (
    <Screen title="Problems">
      <Empty centered>
        <State state="not_yet">This screen is being built.</State>
      </Empty>
    </Screen>
  );
}
