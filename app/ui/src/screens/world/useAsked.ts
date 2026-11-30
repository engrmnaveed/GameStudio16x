import { useEffect, useState } from "react";

import type { Answer } from "../../backend";

export interface Asked<T> {
  /**
   * What to show: the latest answer, or null when there is nothing to show yet.
   * While a new question is out, an earlier value stays on screen; an earlier
   * reason for having none does not.
   */
  answer: Answer<T> | null;
  /** True while the answer to `ask` has not come. */
  asking: boolean;
}

/** Ask each time `ask` is a new function. Only the answer to the newest one is kept. */
export function useAsked<T>(ask: () => Promise<Answer<T>>): Asked<T> {
  const [got, setGot] = useState<{ ask: () => Promise<Answer<T>>; answer: Answer<T> } | null>(null);

  useEffect(() => {
    let gone = false;
    const keep = (answer: Answer<T>) => {
      if (!gone) setGot({ ask, answer });
    };
    ask().then(keep, (error: unknown) =>
      keep({ status: "failed", error: { kind: "io", message: String(error), hint: null } }),
    );
    return () => {
      gone = true;
    };
  }, [ask]);

  const asking = got?.ask !== ask;
  const answer = got && (!asking || got.answer.status === "ok") ? got.answer : null;
  return { answer, asking };
}
