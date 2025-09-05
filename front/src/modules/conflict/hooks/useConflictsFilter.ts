import { useState, useCallback, useMemo } from 'react';

import { useSelector } from 'react-redux';

import type { Conflict } from 'common/api/osrdEditoastApi';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';
import { getSelectedTrainId } from 'reducers/simulationResults/selectors';

import type { ConflictWithTrainNames } from '../types';
import addTrainNamesToConflicts, {
  isTrainInConflict,
  enrichSingleConflict,
  reorderTrainsInConflict,
} from '../utils';

const useConflictsFilter = (
  timetableItems: TimetableItemWithDetails[],
  conflicts: Conflict[] | undefined
) => {
  const selectedTrainId = useSelector(getSelectedTrainId);
  const [showOnlySelectedTrain, setShowOnlySelectedTrain] = useState(false);

  const handleToggleConflictsFilter = useCallback(() => {
    setShowOnlySelectedTrain(!showOnlySelectedTrain);
  }, [showOnlySelectedTrain]);

  const selectedTrainName = useMemo(() => {
    if (!selectedTrainId) return null;

    let selectedTrain = timetableItems.find((item) => item.id === selectedTrainId);

    if (!selectedTrain && selectedTrainId.startsWith('indexedoccurrence_')) {
      const pacedTrainId = `paced_${selectedTrainId.split('_')[1]}`;
      selectedTrain = timetableItems.find((item) => item.id === pacedTrainId);
    }

    return selectedTrain?.name || null;
  }, [selectedTrainId, timetableItems]);

  const totalConflictsCount = useMemo(() => conflicts?.length ?? 0, [conflicts]);

  const selectedTrainConflictsCount = useMemo(() => {
    if (!selectedTrainName) {
      return 0;
    }

    return (
      conflicts?.filter((conflict) => {
        const enrichedConflict = enrichSingleConflict(conflict, timetableItems);
        return isTrainInConflict(enrichedConflict, selectedTrainName, selectedTrainId);
      }).length ?? 0
    );
  }, [conflicts, selectedTrainName, selectedTrainId, timetableItems]);

  const getDisplayedConflicts = useCallback(() => {
    if (!conflicts) {
      return [];
    }
    const enrichedConflicts = addTrainNamesToConflicts(conflicts, timetableItems);

    if (!showOnlySelectedTrain || !selectedTrainName) {
      return enrichedConflicts;
    }

    const reorderedConflicts: ConflictWithTrainNames[] = [];
    enrichedConflicts.forEach((conflict) => {
      if (isTrainInConflict(conflict, selectedTrainName, selectedTrainId)) {
        reorderedConflicts.push(
          reorderTrainsInConflict(conflict, selectedTrainName, selectedTrainId)
        );
      }
    });
    return reorderedConflicts;
  }, [conflicts, showOnlySelectedTrain, selectedTrainName, selectedTrainId]);

  return {
    showOnlySelectedTrain,
    handleToggleConflictsFilter,
    selectedTrainName,
    selectedTrainId,
    totalConflictsCount,
    selectedTrainConflictsCount,
    getDisplayedConflicts,
  };
};

export default useConflictsFilter;
