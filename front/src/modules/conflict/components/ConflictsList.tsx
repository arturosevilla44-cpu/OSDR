import { useMemo } from 'react';

import { useSelector } from 'react-redux';

import type { Conflict } from 'common/api/osrdEditoastApi';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';
import { getSelectedTrainId } from 'reducers/simulationResults/selectors';

import ConflictCard from './ConflictCard';
import type { ConflictWithTrainNames } from '../types';
import addTrainNamesToConflicts from '../utils';

type ConflictsListProps = {
  conflicts: Conflict[];
  timetableItems: TimetableItemWithDetails[];
  onConflictClick: (conflict: ConflictWithTrainNames) => void;
  showOnlySelectedTrain?: boolean;
};

const ConflictsList = ({
  conflicts,
  timetableItems,
  onConflictClick,
  showOnlySelectedTrain = false,
}: ConflictsListProps) => {
  const selectedTrainId = useSelector(getSelectedTrainId);

  const enrichedConflicts = useMemo(
    () => addTrainNamesToConflicts(conflicts, timetableItems),
    [conflicts, timetableItems]
  );

  const selectedTrainName = useMemo(() => {
    if (!selectedTrainId) return null;

    let selectedTrain = timetableItems.find((item) => item.id === selectedTrainId);

    if (!selectedTrain && selectedTrainId.startsWith('indexedoccurrence_')) {
      const pacedTrainId = `paced_${selectedTrainId.split('_')[1]}`;
      selectedTrain = timetableItems.find((item) => item.id === pacedTrainId);
    }

    return selectedTrain?.name || null;
  }, [selectedTrainId, timetableItems]);

  const displayedConflicts = useMemo(() => {
    if (!showOnlySelectedTrain || !selectedTrainName) {
      return enrichedConflicts;
    }

    const filteredConflicts = enrichedConflicts.filter((conflict) => {
      if (
        selectedTrainId?.includes('paced_train_') ||
        selectedTrainId?.startsWith('indexedoccurrence_')
      ) {
        return conflict.trainNames.some((trainName) => {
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

      return conflict.trainNames.includes(selectedTrainName);
    });

    // Reorganize train order in each conflict to show selected train first
    return filteredConflicts.map((conflict) => {
      const trainNames = [...conflict.trainNames];
      const trainCategories = [...conflict.trainCategories];

      let selectedTrainIndex = -1;

      if (
        selectedTrainId?.includes('paced_train_') ||
        selectedTrainId?.startsWith('indexedoccurrence_')
      ) {
        selectedTrainIndex = trainNames.findIndex((trainName) => {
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
    });
  }, [enrichedConflicts, showOnlySelectedTrain, selectedTrainName, selectedTrainId]);

  if (conflicts.length === 0) {
    return null;
  }

  return (
    <div className="conflicts-container">
      {displayedConflicts.map((conflict, index) => (
        <ConflictCard
          key={index}
          conflict={conflict}
          onConflictClick={onConflictClick}
          timetableItems={timetableItems}
        />
      ))}
    </div>
  );
};

export default ConflictsList;
