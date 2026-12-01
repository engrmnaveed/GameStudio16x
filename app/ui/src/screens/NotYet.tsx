import { Empty, State } from "../parts";
import { Screen } from "../shell/Shell";
import type { Area } from "../shell/areas";

/**
 * The page of an area that has its place in the layout and is not built yet. It says when it
 * comes and what it will hold, so that it reads as a later area and not as a broken one.
 */
export function NotYet({ area }: { area: Area }) {
  const when = area.arrives === undefined ? "later" : area.arrives === "a later version" ? "in a later version" : `in ${area.arrives}`;
  return (
    <Screen title={area.label}>
      <Empty title={area.label} centered>
        <State state="not_yet">Comes {when}</State>
        <p>It will hold: {area.holds.charAt(0).toLowerCase() + area.holds.slice(1)}</p>
        <p>Its place in the rail is kept, so that nothing moves when it arrives.</p>
      </Empty>
    </Screen>
  );
}
