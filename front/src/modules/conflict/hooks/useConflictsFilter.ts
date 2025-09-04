import { useState, useCallback, useMemo } from 'react';

import { useSelector } from 'react-redux';

import type { Conflict } from 'common/api/osrdEditoastApi';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';
import { getSelectedTrainId } from 'reducers/simulationResults/selectors';

import addTrainNamesToConflicts from '../utils';

const useConflictsFilter = (
  timetableItemsWithDetails: TimetableItemWithDetails[],
  conflicts: Conflict[] | undefined
) => {
  const selectedTrainId = useSelector(getSelectedTrainId);
  const [showOnlySelectedTrain, setShowOnlySelectedTrain] = useState(false);

  const handleToggleConflictsFilter = useCallback(() => {
    setShowOnlySelectedTrain(!showOnlySelectedTrain);
  }, [showOnlySelectedTrain]);

  const selectedTrainName = useMemo(() => {
    if (!selectedTrainId) return null;

    let selectedTrain = timetableItemsWithDetails.find((item) => item.id === selectedTrainId);

    if (!selectedTrain && selectedTrainId.startsWith('indexedoccurrence_')) {
      const pacedTrainId = `paced_${selectedTrainId.split('_')[1]}`;
      selectedTrain = timetableItemsWithDetails.find((item) => item.id === pacedTrainId);
    }

    return selectedTrain?.name || null;
  }, [selectedTrainId, timetableItemsWithDetails]);

  const totalConflictsCount = useMemo(() => conflicts?.length ?? 0, [conflicts]);

  const selectedTrainConflictsCount = useMemo(() => {
    if (!selectedTrainName) {
      return 0;
    }

    return (
      conflicts?.filter((conflict) => {
        const enrichedConflict = addTrainNamesToConflicts([conflict], timetableItemsWithDetails)[0];

        if (
          selectedTrainId?.includes('paced_train_') ||
          selectedTrainId?.startsWith('indexedoccurrence_')
        ) {
          return enrichedConflict.trainNames.some((trainName) => {
            if (trainName.startsWith(`${selectedTrainName} `)) {
              return true;
            }
            if (trainName === selectedTrainName) {
              return true;
            }
            if (!Number.isNaN(Number(selectedTrainName)) && !Number.isNaN(Number(trainName))) {
              const baseNumber = Number(selectedTrainName);
              const occurrenceNumber = Number(trainName);
              const isOccurrence =
                (occurrenceNumber - baseNumber) % 2 === 0 && occurrenceNumber > baseNumber;
              return isOccurrence;
            }
            return false;
          });
        }

        return enrichedConflict.trainNames.includes(selectedTrainName);
      }).length ?? 0
    );
  }, [conflicts, selectedTrainName, selectedTrainId, timetableItemsWithDetails]);

  return {
    showOnlySelectedTrain,
    handleToggleConflictsFilter,
    selectedTrainName,
    totalConflictsCount,
    selectedTrainConflictsCount,
  };
};

export default useConflictsFilter;
