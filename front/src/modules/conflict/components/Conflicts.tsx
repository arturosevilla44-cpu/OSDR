import type { Conflict } from 'common/api/osrdEditoastApi';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';

import ConflictsList from './ConflictsList';
import ConflictsToolbar from './ConflictsToolbar';
import type { ConflictWithTrainNames } from '../types';

type ConflictsProps = {
  conflicts: Conflict[];
  timetableItems: TimetableItemWithDetails[];
  onConflictClick: (conflict: ConflictWithTrainNames) => void;
  showOnlySelectedTrain: boolean;
  onToggleFilter: () => void;
  selectedTrainName: string | null;
  conflictsCount: number;
};

const Conflicts = ({
  conflicts,
  timetableItems,
  onConflictClick,
  showOnlySelectedTrain,
  onToggleFilter,
  selectedTrainName,
  conflictsCount,
}: ConflictsProps) => (
  <div className="scenario-conflicts">
    <div className="scenario-conflicts-content">
      {selectedTrainName && (
        <ConflictsToolbar
          isFilterActive={showOnlySelectedTrain}
          onToggleFilter={onToggleFilter}
          selectedTrainName={selectedTrainName}
          conflictsCount={conflictsCount}
          disabled={!selectedTrainName}
        />
      )}
      <ConflictsList
        conflicts={conflicts}
        timetableItems={timetableItems}
        onConflictClick={onConflictClick}
        showOnlySelectedTrain={showOnlySelectedTrain}
      />
    </div>
  </div>
);

export default Conflicts;
