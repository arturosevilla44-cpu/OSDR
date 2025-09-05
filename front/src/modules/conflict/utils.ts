import type { Conflict, TrainCategory } from 'common/api/osrdEditoastApi';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';
import computeOccurrenceName from 'modules/timetableItem/helpers/computeOccurrenceName';
import type {
  TimetableItemId,
  OccurrenceId,
  TrainScheduleId,
  TrainId,
} from 'reducers/osrdconf/types';
import { updateSelectedTrainId } from 'reducers/simulationResults';
import type { AppDispatch } from 'store';
import {
  formatEditoastIdToTrainScheduleId,
  formatEditoastIdToPacedTrainId,
  isPacedTrainWithDetails,
  isTrainScheduleId,
  isPacedTrainId,
  isIndexedOccurrenceId,
} from 'utils/trainId';

import type { ConflictWithTrainNames } from './types';

function getConflictTrainNames(
  conflict: Conflict,
  trainMap: Map<TimetableItemId, TimetableItemWithDetails>
): string[] {
  const timetableItemNames = conflict.train_schedule_ids.map(
    (id) => trainMap.get(formatEditoastIdToTrainScheduleId(id))?.name
  );

  const occurrenceNames = conflict.paced_train_occurrence_ids.map((occurrence) => {
    const pacedTrain = trainMap.get(formatEditoastIdToPacedTrainId(occurrence.paced_train_id));
    if (!pacedTrain || !isPacedTrainWithDetails(pacedTrain)) return undefined;

    if (!('exception_key' in occurrence)) {
      // Standard occurrence
      return computeOccurrenceName(pacedTrain.name, occurrence.index);
    }

    if ('index' in occurrence) {
      // Updated exception
      // Check if the exception has a name change group
      // Otherwise, compute the occurrence name
      const namedException = pacedTrain.exceptions.find(
        (exception) => exception.occurrence_index === occurrence.index && exception.train_name
      );
      if (namedException) {
        return namedException.train_name!.value;
      }
      return computeOccurrenceName(pacedTrain.name, occurrence.index);
    }

    // Added exception
    // Check if the exception has a name change group
    // Otherwise, the name is `${pacedTrainName}/+`

    const namedException = pacedTrain.exceptions.find(
      (exception) => exception.key === occurrence.exception_key && exception.train_name
    );
    if (namedException) {
      return namedException.train_name!.value;
    }
    return `${pacedTrain.name}/+`;
  });

  const trainNames = [...timetableItemNames, ...occurrenceNames];
  return trainNames.filter((name): name is string => name !== undefined);
}

function getConflictTrainCategories(
  conflict: Conflict,
  trainMap: Map<TimetableItemId, TimetableItemWithDetails>
): (TrainCategory | null)[] {
  const timetableItemCategories: (TrainCategory | null)[] = conflict.train_schedule_ids.map(
    (id) => {
      const train = trainMap.get(formatEditoastIdToTrainScheduleId(id));
      return train?.category ?? null;
    }
  );

  const occurrenceCategories: (TrainCategory | null)[] = conflict.paced_train_occurrence_ids.map(
    (occurrence) => {
      const pacedTrain = trainMap.get(formatEditoastIdToPacedTrainId(occurrence.paced_train_id));
      if (!pacedTrain || !isPacedTrainWithDetails(pacedTrain)) return null;
      return pacedTrain?.category ?? null;
    }
  );

  const allTrainCategories: (TrainCategory | null)[] = [
    ...timetableItemCategories,
    ...occurrenceCategories,
  ];
  return allTrainCategories;
}

export default function addTrainNamesToConflicts(
  conflicts: Conflict[],
  timetableItems: TimetableItemWithDetails[]
): ConflictWithTrainNames[] {
  const trainMap: Map<TimetableItemId, TimetableItemWithDetails> = new Map();

  for (const timetableItem of timetableItems) {
    trainMap.set(timetableItem.id, timetableItem);
  }

  return conflicts.map((conflict) => ({
    ...conflict,
    trainNames: getConflictTrainNames(conflict, trainMap),
    trainCategories: getConflictTrainCategories(conflict, trainMap),
  }));
}

const isTrainMatch = (trainName: string, selectedTrainName: string) => {
  if (trainName.startsWith(`${selectedTrainName} `) || trainName === selectedTrainName) {
    return true;
  }
  const baseNumber = Number(selectedTrainName);
  const occurrenceNumber = Number(trainName);

  if (Number.isNaN(Number(selectedTrainName)) || Number.isNaN(Number(trainName))) {
    return false;
  }
  return (occurrenceNumber - baseNumber) % 2 === 0 && occurrenceNumber > baseNumber;
};

export function isTrainInConflict(
  conflict: ConflictWithTrainNames,
  selectedTrainName: string,
  selectedTrainId: TrainId | undefined
): boolean {
  if (!selectedTrainId) return false;

  if (isPacedTrainId(selectedTrainId) || isIndexedOccurrenceId(selectedTrainId)) {
    return conflict.trainNames.some((trainName) => isTrainMatch(trainName, selectedTrainName));
  }

  return conflict.trainNames.includes(selectedTrainName);
}

export function reorderTrainsInConflict(
  conflict: ConflictWithTrainNames,
  selectedTrainName: string,
  selectedTrainId: TrainId | undefined
): ConflictWithTrainNames {
  const trainNames = [...conflict.trainNames];
  const trainCategories = [...conflict.trainCategories];

  let selectedTrainIndex = -1;

  if (
    selectedTrainId &&
    (isPacedTrainId(selectedTrainId) || isIndexedOccurrenceId(selectedTrainId))
  ) {
    selectedTrainIndex = trainNames.findIndex((trainName) =>
      isTrainMatch(trainName, selectedTrainName)
    );
  } else {
    selectedTrainIndex = trainNames.indexOf(selectedTrainName);
  }

  // If the selected train is found, move it to the front
  if (selectedTrainIndex > 0) {
    const trainNameToMove = trainNames[selectedTrainIndex];
    const trainCategoryToMove = trainCategories[selectedTrainIndex];

    // Remove the selected train from its current position
    trainNames.splice(selectedTrainIndex, 1);
    trainCategories.splice(selectedTrainIndex, 1);

    // Add it to the front
    trainNames.unshift(trainNameToMove);
    trainCategories.unshift(trainCategoryToMove);
  }

  return {
    ...conflict,
    trainNames,
    trainCategories,
  };
}

export function enrichSingleConflict(
  conflict: Conflict,
  timetableItems: TimetableItemWithDetails[]
): ConflictWithTrainNames {
  const enrichedConflicts = addTrainNamesToConflicts([conflict], timetableItems);
  return enrichedConflicts[0];
}

export function handleTrainClick(
  trainName: string,
  conflict: ConflictWithTrainNames,
  timetableItems: TimetableItemWithDetails[],
  dispatch: AppDispatch
) {
  const trainScheduleIndex = conflict.train_schedule_ids.findIndex((_, index) => {
    const formattedId = `trainschedule_${conflict.train_schedule_ids[index]}`;
    const train = timetableItems.find(
      (item) => isTrainScheduleId(item.id) && item.id === formattedId
    );
    return train?.name === trainName;
  });

  if (trainScheduleIndex !== -1) {
    const trainScheduleId = conflict.train_schedule_ids[trainScheduleIndex];
    const train = timetableItems.find(
      (item) => isTrainScheduleId(item.id) && item.id === `trainschedule_${trainScheduleId}`
    );
    if (train) {
      dispatch(updateSelectedTrainId(train.id as TrainScheduleId));
    }
  } else {
    const occurrenceIndex = conflict.paced_train_occurrence_ids.findIndex((occurrence) => {
      const pacedTrain = timetableItems.find(
        (item) => isPacedTrainId(item.id) && item.id === `paced_${occurrence.paced_train_id}`
      );
      if (!pacedTrain) return false;

      let occurrenceName: string;
      if (!('exception_key' in occurrence)) {
        // Standard occurrence
        occurrenceName = computeOccurrenceName(pacedTrain.name, occurrence.index);
      } else if ('index' in occurrence) {
        // Updated exception
        if ('exceptions' in pacedTrain && pacedTrain.exceptions) {
          const namedException = pacedTrain.exceptions.find(
            (exception) => exception.occurrence_index === occurrence.index && exception.train_name
          );
          if (namedException) {
            occurrenceName = namedException.train_name!.value;
          } else {
            occurrenceName = computeOccurrenceName(pacedTrain.name, occurrence.index);
          }
        } else {
          occurrenceName = computeOccurrenceName(pacedTrain.name, occurrence.index);
        }
      } else if ('exceptions' in pacedTrain && pacedTrain.exceptions) {
        const namedException = pacedTrain.exceptions.find(
          (exception) => exception.key === occurrence.exception_key && exception.train_name
        );
        if (namedException) {
          occurrenceName = namedException.train_name!.value;
        } else {
          occurrenceName = `${pacedTrain.name}/+`;
        }
      } else {
        occurrenceName = `${pacedTrain.name}/+`;
      }
      return occurrenceName === trainName;
    });

    if (occurrenceIndex !== -1) {
      const occurrence = conflict.paced_train_occurrence_ids[occurrenceIndex];
      if (occurrence) {
        if (!('exception_key' in occurrence) && 'index' in occurrence) {
          // Standard occurrence
          const occurrenceId =
            `indexedoccurrence_${occurrence.paced_train_id}_${occurrence.index}` as OccurrenceId;
          dispatch(updateSelectedTrainId(occurrenceId));
        } else if ('exception_key' in occurrence && 'index' in occurrence) {
          // Updated exception
          const occurrenceId =
            `exception_${occurrence.paced_train_id}_${occurrence.exception_key}` as OccurrenceId;
          dispatch(updateSelectedTrainId(occurrenceId));
        } else if ('exception_key' in occurrence) {
          // Added exception
          const occurrenceId =
            `exception_${occurrence.paced_train_id}_${occurrence.exception_key}` as OccurrenceId;
          dispatch(updateSelectedTrainId(occurrenceId));
        }
      }
    }
  }
}
