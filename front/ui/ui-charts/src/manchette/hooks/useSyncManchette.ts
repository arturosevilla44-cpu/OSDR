import { useCallback, useEffect, useMemo, useState } from 'react';

import type { SpaceScale, SpaceTimeChartProps } from '../../spaceTimeChart';
import { DEFAULT_ZOOM_MS_PER_PX, MAX_ZOOM_Y, MIN_ZOOM_Y, ZOOM_Y_DELTA } from '../consts';
import type { ManchetteWithSpaceTimeChartOptions } from './useManchetteWithSpaceTimeChart';
import { getDistance } from '../utils';
import { timeScaleToZoomValue, zoomX } from '../utils/helpers';

export type SyncManchetteState = {
  xZoom: number;
  yZoom: number;
  timeOrigin: number;
  spaceOrigin: number;
  /** current x PIXEL offset from x origin */
  xOffset: number;
  /** current y PIXEL offset from y origin (the current y-scroll of the view. always updates) */
  yOffset: number;
  /** only update after a zoom. used to update back the view scroll value */
  scrollTo: number | null;
  panning: { initialOffset: { x: number; y: number } } | null;
  zoomMode: boolean;
  rect: {
    timeStart: Date;
    timeEnd: Date;
    spaceStart: number; // mm
    spaceEnd: number; // mm
  } | null;
  pixelRect: {
    xStart: number;
    xEnd: number;
    yStart: number;
    yEnd: number;
  } | null;
  isProportional: boolean;
  scales: SpaceScale[];
};

/**
 * This hook can be used to synchronize a manchette and a diagram which has a
 * time scale for X.
 *
 * It provides offsets on both axis and functions to handle some
 * classic behaviors such as zoom, pan and scroll.
 */
const useSyncManchette = ({
  manchetteWithSpaceTimeChartRef,
  diagramRef,
  defaultTimeOrigin = 0,
  defaultSpaceOrigin = 0,
  defaultXOffset = 0,
  options,
}: {
  manchetteWithSpaceTimeChartRef: React.RefObject<HTMLDivElement | null>;
  diagramRef?: React.RefObject<HTMLDivElement | null>;
  height?: number;
  defaultTimeOrigin?: number;
  defaultSpaceOrigin?: number;
  defaultXOffset?: number;
  verticalPadding?: number;
  options?: Partial<ManchetteWithSpaceTimeChartOptions>;
}) => {
  const [isShiftPressed, setIsShiftPressed] = useState(false);
  const [state, setState] = useState<SyncManchetteState>({
    xZoom: timeScaleToZoomValue(DEFAULT_ZOOM_MS_PER_PX),
    yZoom: 1,
    timeOrigin: defaultTimeOrigin,
    spaceOrigin: defaultSpaceOrigin,
    xOffset: defaultXOffset,
    yOffset: 0,
    scrollTo: null,
    panning: null,
    zoomMode: false,
    rect: null,
    pixelRect: null,
    isProportional: true,
    scales: [],
  });

  const { yZoom, yOffset, scrollTo, rect } = state;

  // =========== Shift pressed ===========
  const handleKeyDown = useCallback((event: KeyboardEvent) => {
    if (event.key === 'Shift') {
      setIsShiftPressed(true);
    }
  }, []);

  const handleKeyUp = useCallback((event: KeyboardEvent) => {
    if (event.key === 'Shift') {
      setIsShiftPressed(false);
    }
  }, []);

  useEffect(() => {
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('keyup', handleKeyUp);

    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('keyup', handleKeyUp);
    };
  }, [handleKeyDown, handleKeyUp]);

  // =========== Y Zoom ===========
  const zoomYIn = useCallback(() => {
    const newYZoom = Math.min(yZoom + ZOOM_Y_DELTA, MAX_ZOOM_Y);
    if (newYZoom !== yZoom) {
      const newYOffset = yOffset * (newYZoom / yZoom);

      setState((prev) => ({
        ...prev,
        yZoom: newYZoom,
        yOffset: newYOffset,
        scrollTo: newYOffset,
      }));
    }
  }, [yZoom, yOffset]);

  const zoomYOut = useCallback(() => {
    const newYZoom = Math.max(MIN_ZOOM_Y, yZoom - ZOOM_Y_DELTA);
    if (newYZoom !== yZoom) {
      const newYOffset = yOffset * (newYZoom / yZoom);
      setState((prev) => ({
        ...prev,
        yZoom: newYZoom,
        yOffset: newYOffset,
        scrollTo: newYOffset,
      }));
    }
  }, [yZoom, yOffset]);

  const resetYZoom = useCallback(() => {
    setState((prev) => ({ ...prev, yZoom: 1 }));
  }, []);

  // =========== X Zoom ===========
  const handleXZoom = useCallback(
    (newXZoom: number, xPosition = (diagramRef?.current?.offsetWidth || 0) / 2) => {
      if (!options || options.enableTimeZoom)
        setState((prev) => ({
          ...prev,
          ...zoomX(prev.xZoom, prev.xOffset, newXZoom, xPosition),
        }));
    },
    [options, diagramRef]
  );

  // =========== Y Scroll ===========
  const handleScrollInManchette = useCallback(
    (e: React.UIEvent<HTMLDivElement>) => {
      if (rect) {
        e.preventDefault();
        return;
      }
      if (!isShiftPressed && manchetteWithSpaceTimeChartRef.current) {
        const { scrollTop } = manchetteWithSpaceTimeChartRef.current;
        if (scrollTop || scrollTop === 0) {
          setState((prev) => ({ ...prev, yOffset: scrollTop }));
        }
      }
    },
    [isShiftPressed, manchetteWithSpaceTimeChartRef, rect]
  );

  useEffect(() => {
    if (scrollTo !== null && manchetteWithSpaceTimeChartRef.current) {
      manchetteWithSpaceTimeChartRef.current.scrollTo({
        top: scrollTo,
        behavior: 'instant',
      });
    }
  }, [scrollTo, manchetteWithSpaceTimeChartRef]);

  // =========== On Pan ===========
  const basicOnPan = useCallback(
    (
      payload: Parameters<NonNullable<SpaceTimeChartProps['onPan']>>[0],
      prev: SyncManchetteState
    ) => {
      if (!payload.isPanning) {
        return {
          ...prev,
          panning: null,
          zoomMode: false,
        };
      }

      if (!prev.panning) {
        return {
          ...prev,
          panning: { initialOffset: { x: prev.xOffset, y: prev.yOffset } },
        };
      }

      const newState = { ...prev };
      const { initialOffset } = prev.panning;
      const diff = getDistance(payload.initialPosition, payload.position);
      const manchette = manchetteWithSpaceTimeChartRef.current;

      if (!options || options.enableTimePan) {
        newState.xOffset = initialOffset.x + diff.x;
      }
      if (!options || options.enableSpacePan) {
        let newYOffset = initialOffset.y - diff.y;
        newYOffset = Math.max(newYOffset, 0);
        if (manchette) {
          newYOffset = Math.min(newYOffset, manchette.scrollHeight - manchette.offsetHeight);
          manchette.scrollTop = newYOffset;
        }
        newState.yOffset = newYOffset;
      }

      return newState;
    },
    [manchetteWithSpaceTimeChartRef, options]
  );

  return useMemo(
    () => ({
      syncManchetteState: state,
      setSyncManchetteState: setState,
      isShiftPressed,
      handleScrollInManchette,
      handleXZoom,
      YZoomHelpers: { zoomYIn, zoomYOut, resetZoom: resetYZoom },
      basicOnPan,
    }),
    [
      state,
      isShiftPressed,
      handleScrollInManchette,
      handleXZoom,
      zoomYIn,
      zoomYOut,
      resetYZoom,
      basicOnPan,
    ]
  );
};

export default useSyncManchette;
