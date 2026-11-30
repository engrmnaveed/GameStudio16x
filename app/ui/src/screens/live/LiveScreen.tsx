import { Empty, State } from "../../parts";
import { Screen } from "../../shell/Shell";

/** The Live view screen. Its place is here; the screen itself is being built. */
export function LiveScreen() {
  return (
    <Screen title="Live view">
      <Empty centered>
        <State state="not_yet">This screen is being built.</State>
      </Empty>
    </Screen>
  );
}
