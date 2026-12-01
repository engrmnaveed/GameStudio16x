import { Empty, State } from "../parts";
import { Screen } from "../shell/Shell";
import type { Area } from "../shell/areas";

/** The page of an area that has its place in the layout and is not built yet. It says so in words. */
export function NotYet({ area }: { area: Area }) {
  return (
    <Screen title={area.label}>
      <Empty title={area.label} centered>
        <State state="not_yet">Not yet{area.arrives ? `: arrives in ${area.arrives}` : ""}</State>
        <p>{area.holds}</p>
      </Empty>
    </Screen>
  );
}
