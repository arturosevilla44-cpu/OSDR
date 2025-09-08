import {
  BASE_WAYPOINT_HEIGHT,
  DEFAULT_THEME,
  TRACK_HEIGHT_CONTAINER,
  TrackOccupancyCanvas,
  TrackOccupancyManchette,
  WaypointComponent,
  type HoveredItem,
  type OccupancyZone,
  type SplitPoint,
  type Track,
} from '@osrd-project/ui-charts';
import { keyBy, sortBy } from 'lodash';

import type { SubCategory } from 'common/api/osrdEditoastApi';
import { Spinner } from 'common/Loaders';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';
import type { TrainId } from 'reducers/osrdconf/types';

import getPathStyle from './helpers/getPathStyle';

type OccupancyZonesLayers = {
  waypointId: string;
  operationalPointId: string;
  operationalPointPosition: number;
  operationalPointName?: string;
  zones?: OccupancyZone[];
  tracks?: Track[];
  loading?: boolean;
};

type Path = {
  id: string;
  label: string;
  points: { time: number; position: number }[];
  color: string;
};

export function buildSplitPoints(
  occupancyZonesLayers: OccupancyZonesLayers[] | undefined,
  paths: Path[],
  hoveredItem: HoveredItem | null,
  isDragging: boolean,
  subCategories: SubCategory[] = [],
  timetableItemsWithDetails?: TimetableItemWithDetails[],
  activeWaypointRef?: React.RefObject<HTMLDivElement | null>,
  selectedTrainId?: TrainId,
  onCloseOccupancyLayer?: (waypointId: string) => void,
  handleWaypointClick?: (waypointId: string) => void
): SplitPoint[] {
  if (!occupancyZonesLayers?.length) return [];

  const pathsIndex = keyBy(paths, ({ id }) => id);

  return sortBy(
    occupancyZonesLayers,
    ({ operationalPointPosition }) => operationalPointPosition
  ).map(
    ({
      waypointId,
      operationalPointId,
      operationalPointName,
      operationalPointPosition,
      zones,
      tracks,
      loading,
    }) => ({
      id: operationalPointId,
      position: operationalPointPosition,
      size: (tracks?.length || 0) * TRACK_HEIGHT_CONTAINER + DEFAULT_THEME.timeCaptionsSize,
      spaceTimeChartNode: (
        <TrackOccupancyCanvas
          position={operationalPointPosition}
          tracks={tracks || []}
          occupancyZones={(zones || []).map((zone) => {
            const path = pathsIndex[zone.trainId];
            if (!path) return zone;
            const style = getPathStyle(
              hoveredItem,
              path,
              isDragging,
              subCategories,
              timetableItemsWithDetails,
              selectedTrainId
            );
            return {
              ...zone,
              color: style.color,
              size: style.level === 1 ? 2 : undefined,
            };
          })}
          selectedTrainId={selectedTrainId}
          onClose={() => onCloseOccupancyLayer?.(waypointId)}
          topPadding={BASE_WAYPOINT_HEIGHT}
        />
      ),
      manchetteNode: (
        <TrackOccupancyManchette tracks={tracks || []}>
          <div className="waypoint-wrapper flex justify-start">
            <WaypointComponent
              waypoint={{
                id: waypointId,
                name: (
                  <div className="d-flex flex-row align-items-center">
                    {operationalPointName || operationalPointId}
                    {loading && (
                      <Spinner className="ml-2 small" spinnerClassName="spinner-border-sm" />
                    )}
                  </div>
                ),
                position: operationalPointPosition,
                onClick: handleWaypointClick,
              }}
              waypointRef={activeWaypointRef}
              isActive={false}
              isMenuActive={false}
            />
          </div>
        </TrackOccupancyManchette>
      ),
    })
  );
}
