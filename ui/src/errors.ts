// Errors of the core arrive as a code with named parameters (`voltaris_core::CoreError`); the
// text comes from the `error` section of the dictionary, in the user's language.

import type { CoreError, ErrorCode } from "./bindings";

/**
 * Every code the core can send. `satisfies` makes the compiler reject a code missing here when
 * the core gains one; errors.test.ts checks that each has a text.
 */
export const ERROR_CODES = {
  UnknownBlock: true,
  UnknownWire: true,
  UnknownPort: true,
  UnknownParam: true,
  DuplicateId: true,
  BadDirection: true,
  SelfLoop: true,
  DuplicateWire: true,
  InvalidValue: true,
  InvalidCurves: true,
  BadFormula: true,
  UnknownLimit: true,
  BadRange: true,
  BadVariable: true,
  UnknownScenario: true,
  BadComponent: true,
  BadProfile: true,
  UnknownProfile: true,
  BadChart: true,
  UnknownChart: true,
  BadTable: true,
  UnknownTable: true,
  BadText: true,
  UnknownText: true,
  BadPage: true,
  UnknownPage: true,
  BadGroup: true,
  BadName: true,
  UnknownGroup: true,
  BlockInGroup: true,
  EmptyGroup: true,
  BadGeometry: true,
  ResistanceFromGeometry: true,
  BadCustom: true,
  NothingToUndo: true,
  NothingToRedo: true,
  FileIo: true,
  FileParse: true,
  UnsupportedVersion: true,
  InvalidComponent: true,
  NoAxes: true,
  NoProfiles: true,
  BadAxis: true,
  DuplicateAxis: true,
  TooManyCases: true,
  NoSuchScenario: true,
  NoSuchComponent: true,
  NoSuchRun: true,
  NotATimeline: true,
  NoFilePath: true,
  NetlistFormulas: true,
  Internal: true,
} satisfies Record<ErrorCode, true>;

/** Whether `value` is an error of the core (anything else is an error of Tauri itself). */
export function isCoreError(value: unknown): value is CoreError {
  return typeof value === "object" && value !== null && "code" in value &&
    typeof value.code === "string" && value.code in ERROR_CODES;
}

/**
 * Text of an error for the user. `t` is the translation function (i18next's `t`); other errors
 * (from Tauri itself) are shown as they come.
 */
export function describeError(
  error: unknown,
  t: (key: string, params: Record<string, string>) => string,
): string {
  if (isCoreError(error)) {
    const params: Record<string, string> = {};
    for (const [k, v] of Object.entries(error.params)) {
      if (v !== undefined) params[k] = v;
    }
    return t(`error.${error.code}`, params);
  }
  return typeof error === "string" ? error : JSON.stringify(error);
}
