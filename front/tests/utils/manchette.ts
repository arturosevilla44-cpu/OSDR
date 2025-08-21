import { expect } from '@playwright/test';

import readJsonFile from './file-utils';
import type { TimetableFilterTranslations } from './types';
const frScenarioTranslations: TimetableFilterTranslations = readJsonFile<{
  main: TimetableFilterTranslations;
}>('public/locales/fr/operational-studies.json').main;

export type Waypoint = {
  name: string;
  ch: string;
  offset: number;
  checked?: boolean;
};

const requestedPointKey = `${frScenarioTranslations.requestedPointUnknown} (1)`;
export const expectedWaypointsPanelData: Record<string, Partial<Waypoint>> = {
  North_East_station: { ch: 'BV', offset: 0.0, checked: true },
  Mid_East_station: { ch: 'BV', offset: 19.5, checked: true },
  [requestedPointKey]: { ch: '', offset: 22.42, checked: true },
  Mid_West_station: { ch: 'BV', offset: 33.95, checked: true },
  North_West_station: { ch: 'BC', offset: 47.69, checked: true },
};

export const expectedWaypointsListData: Record<string, Partial<Waypoint>> = {
  North_East_station: { ch: 'BV', offset: 0.0 },
  Mid_East_station: { ch: 'BV', offset: 19.5 },
  Mid_West_station: { ch: 'BV', offset: 34 },
  North_West_station: { ch: 'BC', offset: 47.7 },
};

export function verifyWaypointsData(
  actualWaypoints: Waypoint[],
  expectedWaypoints: Record<string, Partial<Waypoint>>
): void {
  const actualNames = actualWaypoints.map((w) => w.name);
  expect(new Set(actualNames)).toEqual(new Set(Object.keys(expectedWaypoints)));

  expect(actualWaypoints).toHaveLength(Object.keys(expectedWaypoints).length);
  for (const wp of actualWaypoints) {
    const expected = expectedWaypoints[wp.name];
    expect(expected).toBeTruthy();
    expect(wp.ch).toBe(expected.ch);
    expect(wp.offset).toBe(expected.offset);
    if (wp.checked) expect(wp.checked).toBe(expected.checked);
  }
}
