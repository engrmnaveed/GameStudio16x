// The two questions the Problems screen asks beside the list: what a code means,
// and what the file says.

import { useEffect, useRef, useState } from "react";

import type { Answer, Explanation, FileText } from "../../backend";
import { useStudio } from "../../state/studio";

/** A call that broke before the core could answer, said as any other failure. */
function broken<T>(error: unknown): Answer<T> {
  const message = error instanceof Error ? error.message : String(error);
  return { status: "failed", error: { kind: "io", message, hint: null } };
}

/**
 * What a code means, from the engine's own help. Each code is asked once and its
 * answer is kept while the caller lives. Null until it is known.
 */
export function useExplanation(code: string | null): Answer<Explanation> | null {
  const { backend } = useStudio();
  const asked = useRef(new Set<string>());
  const [answers, setAnswers] = useState<ReadonlyMap<string, Answer<Explanation>>>(new Map());

  useEffect(() => {
    if (code === null || asked.current.has(code)) return;
    asked.current.add(code);
    const keep = (answer: Answer<Explanation>) => setAnswers((old) => new Map(old).set(code, answer));
    backend.explain(code).then(keep, (error: unknown) => keep(broken(error)));
  }, [backend, code]);

  return code === null ? null : (answers.get(code) ?? null);
}

/**
 * The text of a project file. It is read again each time `version` changes,
 * because the file may have. The last text of the same file stays until the new
 * one is here; the text of another file is never shown.
 */
export function useFileText(path: string | null, version: unknown): Answer<FileText> | null {
  const { backend } = useStudio();
  const [read, setRead] = useState<{ path: string; answer: Answer<FileText> } | null>(null);

  useEffect(() => {
    if (path === null) {
      // Nothing is looked at, so nothing is kept: it would be old by the time it is wanted.
      setRead(null);
      return;
    }
    let gone = false;
    const keep = (answer: Answer<FileText>) => {
      if (!gone) setRead({ path, answer });
    };
    backend.readFile(path).then(keep, (error: unknown) => keep(broken(error)));
    return () => {
      gone = true;
    };
  }, [backend, path, version]);

  return read !== null && read.path === path ? read.answer : null;
}
