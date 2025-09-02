import { useRef, useState, useLayoutEffect } from 'react';

import dayjs from 'dayjs';
import { useTranslation } from 'react-i18next';
import { useDispatch } from 'react-redux';

import { useSubCategoryContext } from 'common/SubCategoryContext';
import isMainCategory from 'modules/rollingStock/helpers/category';
import { getTrainCategoryClassName } from 'modules/timetableItem/components/Timetable/utils';
import OSRDTooltip from 'common/OSRDTooltip';
import type { TimetableItemWithDetails } from 'modules/timetableItem/components/Timetable/types';
import computeOccurrenceName from 'modules/timetableItem/helpers/computeOccurrenceName';
import type { OccurrenceId, TrainScheduleId } from 'reducers/osrdconf/types';
import { updateSelectedTrainId } from 'reducers/simulationResults';
import { isTrainScheduleId, isPacedTrainId } from 'utils/trainId';

import type { ConflictWithTrainNames } from '../types';

const formatToLocalTime = (dateString: string) => dayjs.utc(dateString).local().format('HH:mm:ss');

const ConflictCard = ({
  conflict,
  onConflictClick,
  timetableItems,
}: {
  conflict: ConflictWithTrainNames;
  onConflictClick: (conflict: ConflictWithTrainNames) => void;
  timetableItems: TimetableItemWithDetails[];
}) => {
  const { t } = useTranslation('operational-studies', { keyPrefix: 'main' });
  const dispatch = useDispatch();
  const [visibleTrains, setVisibleTrains] = useState<number[]>([]);
  const [showOthers, setShowOthers] = useState(false);
  const [isOthersTooltipOpen, setIsOthersTooltipOpen] = useState(false);

  const initialVisibleTrains = [...Array(conflict.trainNames.length).keys()];
  const trainsContainerRef = useRef<HTMLDivElement>(null);
  const othersTagRef = useRef<HTMLDivElement>(null);

  const start_time = formatToLocalTime(conflict.start_time);
  const end_time = formatToLocalTime(conflict.end_time);
  const start_date = dayjs(conflict.start_time).format('DD/MM/YYYY');

  const subCategories = useSubCategoryContext();

  const handleTrainClick = (trainName: string, event: React.MouseEvent) => {
    event.stopPropagation();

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
  };

  useLayoutEffect(() => {
    if (!trainsContainerRef.current) return;

    const container = trainsContainerRef.current;
    const trainCardElements = container.querySelectorAll('.train-name-card:not(.other-trains)');
    const visibleTrainIndices: number[] = [];

    trainCardElements.forEach((cardElement, trainIndex) => {
      const trainCardElement = cardElement as HTMLElement;

      const trainCardBounds = trainCardElement.getBoundingClientRect();
      const containerBounds = container.getBoundingClientRect();

      // Check if the train card is fully visible within the container
      const isHorizontallyVisible =
        trainCardBounds.right <= containerBounds.right &&
        trainCardBounds.left >= containerBounds.left;
      const isVerticallyVisible =
        trainCardBounds.bottom <= containerBounds.bottom &&
        trainCardBounds.top >= containerBounds.top;
      const isTrainCardFullyVisible = isHorizontallyVisible && isVerticallyVisible;

      if (isTrainCardFullyVisible) {
        visibleTrainIndices.push(trainIndex);
      }
    });

    setVisibleTrains(visibleTrainIndices);
    setShowOthers(visibleTrainIndices.length < conflict.trainNames.length);
  }, [conflict.trainNames]);

  return (
    <div
      className="conflict-card"
      // onClick={() => onConflictClick(conflict)}
      // role="button"
      // tabIndex={0}
    >
      <div className="conflict-info">
        <div className="conflict-type">{t(conflict.conflict_type)}</div>
        <div className="start-and-end-time">
          <div className="start-time" title={start_time}>
            {start_time}
          </div>
          <div className="end-time" title={end_time}>
            {end_time}
          </div>
        </div>
        <div className="departure-date" title={start_date}>
          {start_date}
        </div>
      </div>

      <div className="trains-name" ref={trainsContainerRef}>
        {conflict.trainNames.map((trainName, idx) => {
          const trainsToDisplay = visibleTrains.length === 0 ? initialVisibleTrains : visibleTrains;

          if (!trainsToDisplay.includes(idx)) {
            return null;
          }
          const category = conflict.trainCategories[idx];

          const currentSubCategory =
            category && !isMainCategory(category)
              ? subCategories?.find((opt) => opt.code === category.sub_category_code)
              : null;

          return (
            <div
              key={`train-${idx}-${trainName}`}
              className={`train-name-card ${getTrainCategoryClassName(category, 'text')}`}
              style={{
                color: currentSubCategory?.color,
              }}
              title={trainName}
              onClick={(event) => handleTrainClick(trainName, event)}
              role="button"
              tabIndex={0}
            >
              <span>{trainName}</span>
            </div>
          );
        })}
        {/* Show the "Others" card if there are more trains than visible */}
        {showOthers && (
          <div
            ref={othersTagRef}
            className="train-name-card train-category-text-None other-trains"
            onMouseEnter={() => setIsOthersTooltipOpen(true)}
            onMouseLeave={() => setIsOthersTooltipOpen(false)}
          >
            <span>
              {t('conflicts.otherTrains', {
                count: conflict.trainNames.length - visibleTrains.length,
              })}
            </span>
          </div>
        )}
        {isOthersTooltipOpen && showOthers && (
          <OSRDTooltip
            containerRef={othersTagRef}
            isOpen={isOthersTooltipOpen}
            header={t('conflicts.trainsInConflictTitle')}
            items={conflict.trainNames.filter((_, index) => !visibleTrains.includes(index))}
            offsetRatio={{ top: 1.2 }}
            reverseIfOverflow
          />
        )}
      </div>

      <div className="conflict-separator" />
      <div className="conflict-separator-bottom" />
    </div>
  );
};

export default ConflictCard;
