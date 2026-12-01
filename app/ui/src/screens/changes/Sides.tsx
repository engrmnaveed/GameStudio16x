// Both sides of one changed file: the text with its changed lines marked, the two
// pictures side by side, or why neither can be shown.

import { useEffect, useState } from "react";

import { AnswerView, Button, Mono, Picture } from "../../parts";
import type { Answer, DiffLine, FileChange, FileSides } from "../../backend";
import { useStudio } from "../../state/studio";
import styles from "./changes.module.css";
import { fold } from "./model";

const SIGN = { same: " ", added: "+", removed: "−" } as const;
const WORD = { same: "the same", added: "added", removed: "removed" } as const;

function Line({ line }: { line: DiffLine }) {
  return (
    <tr className={styles[line.change]}>
      <td className={styles.number}>{line.before ?? ""}</td>
      <td className={styles.number}>{line.after ?? ""}</td>
      <td className={styles.sign} aria-label={WORD[line.change]}>
        {SIGN[line.change]}
      </td>
      <td className={styles.text}>{line.text}</td>
    </tr>
  );
}

function Text({ lines }: { lines: DiffLine[] }) {
  const [unfolded, setUnfolded] = useState<ReadonlySet<number>>(new Set());
  if (lines.length === 0) return <p className={styles.quiet}>The file is empty on both sides.</p>;
  const pieces = fold(lines);
  return (
    <table className={styles.diff} aria-label="Lines as accepted and now">
      <thead>
        <tr>
          <th scope="col">Accepted</th>
          <th scope="col">Now</th>
          <th scope="col" className={styles.hidden}>
            Change
          </th>
          <th scope="col" className={styles.hidden}>
            Text
          </th>
        </tr>
      </thead>
      <tbody>
        {pieces.map((piece, index) =>
          piece.kind === "lines" || unfolded.has(index) ? (
            piece.lines.map((line) => <Line key={`${line.before}:${line.after}`} line={line} />)
          ) : (
            <tr key={`fold-${index}`} className={styles.fold}>
              <td colSpan={4}>
                <Button quiet onClick={() => setUnfolded(new Set([...unfolded, index]))}>
                  Show {piece.lines.length} lines that are the same
                </Button>
              </td>
            </tr>
          ),
        )}
      </tbody>
    </table>
  );
}

export function Sides({ file }: { file: FileChange }) {
  const { backend, picturesEpoch } = useStudio();
  const [answer, setAnswer] = useState<Answer<FileSides> | null>(null);

  // Asked again when the file is another version, or the pictures on disk may have changed.
  useEffect(() => {
    let gone = false;
    setAnswer(null);
    void backend.fileSides(file.path).then((sides) => {
      if (!gone) setAnswer(sides);
    });
    return () => {
      gone = true;
    };
  }, [backend, file.path, file.version, picturesEpoch]);

  return (
    <div className={styles.sides}>
      <AnswerView answer={answer} waiting="Reading both sides…">
        {({ sides }) => {
          if (sides.kind === "text") return <Text lines={sides.lines} />;
          if (sides.kind === "other") return <p className={styles.quiet}>{sides.reason}</p>;
          return (
            <div className={styles.pictures}>
              {(
                [
                  ["Accepted", sides.before, "as you accepted it"],
                  ["Now", sides.after, "as it is now"],
                ] as const
              ).map(([label, image, words]) => (
                <figure key={label} className={styles.figure}>
                  <figcaption>{label}</figcaption>
                  {image ? (
                    <Picture image={image} alt={`${file.path}, ${words}`} className={styles.picture} />
                  ) : (
                    <p className={styles.quiet}>
                      {label === "Accepted" ? (
                        file.change === "added" ? (
                          "There was no such file."
                        ) : (
                          "The studio did not keep it."
                        )
                      ) : (
                        <>
                          <Mono>{file.path}</Mono> is gone.
                        </>
                      )}
                    </p>
                  )}
                </figure>
              ))}
            </div>
          );
        }}
      </AnswerView>
    </div>
  );
}
