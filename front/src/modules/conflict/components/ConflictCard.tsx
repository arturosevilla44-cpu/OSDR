import { useRef, useState, useLayoutEffect } from 'react';

import dayjs from 'dayjs';
import { useTranslation } from 'react-i18next';

import { useSubCategoryContext } from 'common/SubCategoryContext';
import isMainCategory from 'modules/rollingStock/helpers/category';
import { getTrainCategoryClassName } from 'modules/timetableItem/components/Timetable/utils';
import OSRDTooltip from 'common/OSRDTooltip';

import type { ConflictWithTrainNames } from '../types';

const formatToLocalTime = (dateString: string) => dayjs.utc(dateString).local().format('HH:mm:ss');

const ConflictCard = ({
  conflict,
  onConflictClick,
}: {
  conflict: ConflictWithTrainNames;
  onConflictClick: (conflict: ConflictWithTrainNames) => void;
}) => {
  const { t } = useTranslation('operational-studies', { keyPrefix: 'main' });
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
      onClick={() => onConflictClick(conflict)}
      role="button"
      tabIndex={0}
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
