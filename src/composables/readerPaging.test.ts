/// <reference types="vitest" />

import { describe, expect, it } from "vitest";
import {
  clampIndex,
  computeNextIndex,
  computePrevIndex,
  getSingleModeStep,
  normalizeSpreadStart,
} from "./readerPaging";

describe("readerPaging", () => {
  it("单页模式每次步进 1", () => {
    expect(getSingleModeStep("single", "single", 0, false)).toBe(1);
    expect(getSingleModeStep("single", "single", 5, true)).toBe(1);
  });

  it("双页模式在封面后每次步进 2", () => {
    expect(getSingleModeStep("single", "double", 0, false)).toBe(1);
    expect(getSingleModeStep("single", "double", 1, false)).toBe(2);
    expect(getSingleModeStep("single", "double", 2, true)).toBe(2);
  });

  it("索引边界会被 clamp", () => {
    expect(clampIndex(-5, 12)).toBe(0);
    expect(clampIndex(99, 12)).toBe(11);
    expect(clampIndex(3, 0)).toBe(0);
  });

  it("双页起点规范化为奇数页（封面除外）", () => {
    expect(normalizeSpreadStart(0, 20)).toBe(0);
    expect(normalizeSpreadStart(2, 20)).toBe(1);
    expect(normalizeSpreadStart(3, 20)).toBe(3);
  });

  it("next/prev 在边界不越界", () => {
    expect(computeNextIndex(10, 11, "single", "single")).toBe(10);
    expect(computePrevIndex(0, 11, "single", "single")).toBe(0);
  });

  it("双页模式 next/prev 使用 2 页步进", () => {
    expect(computeNextIndex(1, 30, "single", "double")).toBe(3);
    expect(computePrevIndex(5, 30, "single", "double")).toBe(3);
  });
});
