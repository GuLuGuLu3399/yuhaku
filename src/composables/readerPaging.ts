export type ReadMode = "single" | "scroll";
export type ViewLayout = "single" | "double";

export function clampIndex(index: number, pageCount: number): number {
  if (pageCount <= 0) {
    return 0;
  }

  return Math.max(0, Math.min(index, pageCount - 1));
}

export function normalizeSpreadStart(index: number, pageCount: number): number {
  const targetIndex = clampIndex(index, pageCount);
  if (targetIndex <= 0) {
    return 0;
  }

  return targetIndex % 2 === 1 ? targetIndex : targetIndex - 1;
}

export function getSingleModeStep(
  readMode: ReadMode,
  viewLayout: ViewLayout,
  currentIndex: number,
  forBackward = false,
): number {
  if (readMode !== "single" || viewLayout !== "double") {
    return 1;
  }

  if (forBackward) {
    return currentIndex > 1 ? 2 : 1;
  }

  return currentIndex > 0 ? 2 : 1;
}

export function computeNextIndex(
  currentIndex: number,
  pageCount: number,
  readMode: ReadMode,
  viewLayout: ViewLayout,
): number {
  const step = getSingleModeStep(readMode, viewLayout, currentIndex, false);
  return clampIndex(currentIndex + step, pageCount);
}

export function computePrevIndex(
  currentIndex: number,
  pageCount: number,
  readMode: ReadMode,
  viewLayout: ViewLayout,
): number {
  const step = getSingleModeStep(readMode, viewLayout, currentIndex, true);
  return clampIndex(currentIndex - step, pageCount);
}
