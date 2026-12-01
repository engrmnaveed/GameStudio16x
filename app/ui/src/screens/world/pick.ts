import type { Region } from "../../backend";

/**
 * The region under a point of the picture, in the picture's own pixels.
 *
 * Where regions overlap, the smallest one that contains the point wins, among
 * those of which at least half can be seen; only when there is none, among the
 * rest. This is a rule of thumb, not what the game drew: a small thing usually
 * sits on or in front of a larger one, but a region is a rectangle around a
 * shape, so the pick can still be wrong. The list reaches every entity whatever
 * the picture does. Equal sizes: the later one wins.
 */
export function pick(regions: readonly Region[], x: number, y: number): Region | null {
  let best: Region | null = null;
  let bestArea = Infinity;
  let bestSeen = false;
  for (const region of regions) {
    const [left, top, width, height] = region.rect;
    if (x < left || y < top || x >= left + width || y >= top + height) continue;
    const area = width * height;
    const seen = region.visible === null || region.visible >= 0.5;
    if ((seen && !bestSeen) || (seen === bestSeen && area <= bestArea)) {
      best = region;
      bestArea = area;
      bestSeen = seen;
    }
  }
  return best;
}
