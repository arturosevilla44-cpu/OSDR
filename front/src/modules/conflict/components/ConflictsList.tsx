import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';

import ConflictCard from './ConflictCard';
import type { ConflictWithTrainNames } from '../types';

type ConflictsListProps = {
  timetableItems: TimetableItemWithDetails[];
  onConflictClick: (conflict: ConflictWithTrainNames) => void;
  getDisplayedConflicts: () => ConflictWithTrainNames[];
};

const ConflictsList = ({
  timetableItems,
  onConflictClick,
  getDisplayedConflicts,
}: ConflictsListProps) => (
  <div className="conflicts-container">
    {getDisplayedConflicts().map((conflict, index) => (
      <ConflictCard
        key={index}
        conflict={conflict}
        onConflictClick={onConflictClick}
        timetableItems={timetableItems}
      />
    ))}
  </div>
);

export default ConflictsList;
