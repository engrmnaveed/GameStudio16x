import { Empty, State } from "../../parts";
import { Screen } from "../../shell/Shell";

/** The World screen. Its place is here; the screen itself is being built. */
export function WorldScreen() {
  return (
    <Screen title="World">
      <Empty centered>
        <State state="not_yet">This screen is being built.</State>
      </Empty>
    </Screen>
  );
}
