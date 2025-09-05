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
  getDisplayedConflicts: () => ConflictWithTrainNames[];
};

const Conflicts = ({
  timetableItems,
  onConflictClick,
  showOnlySelectedTrain,
  onToggleFilter,
  selectedTrainName,
  conflictsCount,
  getDisplayedConflicts,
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
        timetableItems={timetableItems}
        onConflictClick={onConflictClick}
        getDisplayedConflicts={getDisplayedConflicts}
      />
    </div>
  </div>
);

export default Conflicts;
