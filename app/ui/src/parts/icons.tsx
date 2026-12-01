// Icons from shapes. The alphabet is the five shapes games are drawn from here
// (box, roof, wedge, cylinder, cone), flat-shaded in three tones of the current
// colour: the lit face full, the others dimmer.

import type { ReactNode } from "react";

const LIT = 1;
const SIDE = 0.62;
const SHADE = 0.36;

function face(points: string, tone: number) {
  return <polygon points={points} fill="currentColor" opacity={tone} />;
}

const SHAPES = {
  /** A block, seen from above at an angle. */
  box: (
    <>
      {face("8,1.8 14,5 8,8.2 2,5", LIT)}
      {face("2,5 8,8.2 8,14.6 2,11.4", SIDE)}
      {face("14,5 8,8.2 8,14.6 14,11.4", SHADE)}
    </>
  ),
  /** A wedge pointing right: play. */
  wedge: (
    <>
      {face("3.5,2.2 13.6,8 3.5,8", LIT)}
      {face("3.5,8 13.6,8 3.5,13.8", SIDE)}
    </>
  ),
  /** A cone: something to mind. */
  cone: (
    <>
      {face("8,1.4 8,14.4 2.2,12", LIT)}
      {face("8,1.4 13.8,12 8,14.4", SHADE)}
    </>
  ),
  /** A cylinder: a run, kept. */
  cylinder: (
    <>
      <ellipse cx="8" cy="4.2" rx="5.6" ry="2.4" fill="currentColor" opacity={LIT} />
      <path d="M2.4 6.1v5.7c0 1.3 2.5 2.4 5.6 2.4V8.5c-3.1 0-5.6-1.1-5.6-2.4Z" fill="currentColor" opacity={SIDE} />
      <path d="M13.6 6.1v5.7c0 1.3-2.5 2.4-5.6 2.4V8.5c3.1 0 5.6-1.1 5.6-2.4Z" fill="currentColor" opacity={SHADE} />
    </>
  ),
  /** A roof over a low wall: a place to work. */
  roof: (
    <>
      {face("8,2 14,6.6 8,9.6 2,6.6", LIT)}
      {face("2,8.2 8,11.2 8,14.4 2,11.4", SIDE)}
      {face("14,8.2 8,11.2 8,14.4 14,11.4", SHADE)}
    </>
  ),
  /** Two halves of a block, apart: what changed. */
  halves: (
    <>
      {face("2,3.4 6.6,5.8 6.6,13.6 2,11.2", LIT)}
      {face("9.4,5.8 14,3.4 14,11.2 9.4,13.6", SHADE)}
    </>
  ),
  /** Three low blocks in a row: frames in order. */
  row: (
    <>
      {face("1.6,6 5,6 5,11.4 1.6,11.4", LIT)}
      {face("6.3,6 9.7,6 9.7,11.4 6.3,11.4", SIDE)}
      {face("11,6 14.4,6 14.4,11.4 11,11.4", SHADE)}
    </>
  ),
  /** A block inside a ring: what the game runs on. */
  core: (
    <>
      <circle cx="8" cy="8" r="6.2" fill="none" stroke="currentColor" strokeWidth="1.4" opacity={SIDE} />
      {face("8,4.6 11,6.2 8,7.8 5,6.2", LIT)}
      {face("5,6.2 8,7.8 8,11.4 5,9.8", SIDE)}
      {face("11,6.2 8,7.8 8,11.4 11,9.8", SHADE)}
    </>
  ),
} satisfies Record<string, ReactNode>;

export type IconName = keyof typeof SHAPES;

/** A 16-pixel icon in the current colour. It is decoration: the word beside it carries the meaning. */
export function Icon({ name, size = 16 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      {SHAPES[name]}
    </svg>
  );
}
