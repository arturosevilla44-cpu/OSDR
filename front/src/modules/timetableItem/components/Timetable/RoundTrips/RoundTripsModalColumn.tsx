import { useLayoutEffect, useRef, useState } from 'react';

import { ArrowRight, ArrowSwitch } from '@osrd-project/ui-icons';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';

import type { TimetableItemId } from 'reducers/osrdconf/types';

import type { PairingCandidates, PairingItem } from '../types';
import RoundTripsModalCard from './RoundTripsModalCard';
import RoundTripsModalPairingColumn from './RoundTripsModalPairingColumn';

const PAIRING_ITEM_OUTLINE_WIDTH = 4;
const ROUNDING_BLOCK_HEIGHT = 20; // Height of the pseudo-element for rounding effect

type RoundTripsModalColumnProps = {
  setPairingItems: React.Dispatch<React.SetStateAction<PairingItem[]>>;
  itemIdToPair?: TimetableItemId;
  setItemIdToPair?: (itemToPair?: TimetableItemId) => void;
  hideColumn?: boolean;
  getPairingCandidates?: (itemIdToPair: TimetableItemId) => {
    suggestions: PairingItem[];
    others: PairingItem[];
  };
} & (
  | {
      type: 'todo' | 'oneWays';
      pairingItems: PairingItem[];
    }
  | {
      type: 'roundTrips';
      pairingItems: { pair: [PairingItem, PairingItem]; isValid: boolean }[];
    }
);

const RoundTripsModalColumn = ({
  setPairingItems,
  itemIdToPair,
  setItemIdToPair,
  hideColumn = false,
  getPairingCandidates,
  type,
  pairingItems,
}: RoundTripsModalColumnProps) => {
  const { t } = useTranslation('operational-studies', { keyPrefix: 'main.roundTripsModal' });

  const columnWrapperRef = useRef<HTMLDivElement>(null);
  const [pairingIndicatorTop, setPairingIndicatorTop] = useState<number | undefined>();
  const [pairingCandidates, setPairingCandidates] = useState<PairingCandidates>();

  const restoreItems = (itemsToMove: [PairingItem, PairingItem | null]) => {
    const formattedItems: PairingItem[] = itemsToMove
      .filter((item) => item !== null)
      .map((item) => ({
        ...item,
        status: 'todo',
      }));

    setPairingItems((prevData) => [
      ...formattedItems,
      ...prevData.filter((item) => !formattedItems.some((itemToMove) => itemToMove.id === item.id)),
    ]);
  };

  const moveItemToOneWays = (itemToMove: PairingItem) => {
    setPairingItems((prevData) => [
      { ...itemToMove, status: 'oneWays' },
      ...prevData.filter((item) => itemToMove.id !== item.id),
    ]);
  };

  const openPairingMode = (itemId: TimetableItemId) => {
    setItemIdToPair?.(itemId);
    setPairingCandidates(getPairingCandidates?.(itemId));
  };

  // Logic to check if the pairing item is the first visible item of the column
  // and display a round effect above the pairing item to visually connect it
  // with the pairing column
  useLayoutEffect(() => {
    const checkFirstVisibleItem = () => {
      if (!columnWrapperRef.current || !itemIdToPair) {
        setPairingIndicatorTop(undefined);
        return;
      }

      const columnWrapper = columnWrapperRef.current;
      const pairingCards = columnWrapper.querySelectorAll('.pairing-item-wrapper');
      if (pairingCards.length === 0) {
        setPairingIndicatorTop(undefined);
        return;
      }

      const firstPairingCard = pairingCards[0] as HTMLElement;
      const columnWrapperRect = columnWrapper.getBoundingClientRect();
      const cardRect = firstPairingCard.getBoundingClientRect();

      // Get the top position of the card with outline included
      const cardTopWithOutline = cardRect.top - PAIRING_ITEM_OUTLINE_WIDTH;

      const isCompletelyVisible = cardTopWithOutline >= columnWrapperRect.top;

      if (isCompletelyVisible) {
        // Put the pseudo-element above the outline
        setPairingIndicatorTop(cardTopWithOutline - columnWrapperRect.top - ROUNDING_BLOCK_HEIGHT);
      } else if (cardTopWithOutline < columnWrapperRect.top) {
        // Put the pseudo-element above the wrapper
        setPairingIndicatorTop(-ROUNDING_BLOCK_HEIGHT);
      } else {
        // Hide the pseudo-element if the card is not visible
        setPairingIndicatorTop(undefined);
      }
    };

    checkFirstVisibleItem();

    const columnWrapper = columnWrapperRef.current;
    if (columnWrapper) {
      columnWrapper.addEventListener('scroll', checkFirstVisibleItem);
      return () => columnWrapper.removeEventListener('scroll', checkFirstVisibleItem);
    }

    return undefined;
  }, [itemIdToPair]);

  return (
    <section
      ref={columnWrapperRef}
      className={cx('round-trips-modal-column-wrapper', {
        'round-trips-column': type === 'roundTrips',
        'hide-column': hideColumn,
        'show-pairing-indicator': pairingIndicatorTop !== undefined,
      })}
    >
      {pairingIndicatorTop !== undefined && (
        <div className="before-rounding-block" style={{ top: pairingIndicatorTop }} />
      )}
      <div className="scroll-container">
        <div className="round-trips-modal-column">
          <h2 className={cx('column-title', {})}>
            {type === 'oneWays' && <ArrowRight />}
            {type === 'roundTrips' && <ArrowSwitch />}
            <span>{t(type)}</span>
            <div className="item-count">{pairingItems.length}</div>
          </h2>
          <div className="column-wrapper">
            {type !== 'roundTrips' &&
              (pairingItems.length === 0 ? (
                <div className="card-placeholder" />
              ) : (
                pairingItems.map((pairingItem) => (
                  <div
                    className={cx('round-trips-card-wrapper', {
                      'pairing-item-wrapper': itemIdToPair === pairingItem.id,
                    })}
                    key={pairingItem.id}
                  >
                    <RoundTripsModalCard
                      key={pairingItem.id}
                      pairingItem={pairingItem}
                      isItemToPair={itemIdToPair === pairingItem.id}
                      restoreItems={() => restoreItems([pairingItem, null])}
                      moveItemToOneWays={moveItemToOneWays}
                      openPairingMode={openPairingMode}
                    />
                  </div>
                ))
              ))}
            {type === 'roundTrips' &&
              (pairingItems.length === 0 ? (
                <div className="round-trip-pair">
                  <div className="card-placeholder" />
                  <div className="separator" />
                  <div className="card-placeholder" />
                </div>
              ) : (
                pairingItems.map(({ pair: [pairA, pairB], isValid }) => (
                  <div className="round-trip-pair" key={`${pairA.id}-${pairB.id}`}>
                    <RoundTripsModalCard
                      pairingItem={pairA}
                      restoreItems={() => restoreItems([pairA, pairB])}
                    />
                    <div
                      className={cx('separator', {
                        valid: isValid,
                        invalid: !isValid,
                      })}
                    />
                    <RoundTripsModalCard
                      pairingItem={pairB}
                      restoreItems={() => restoreItems([pairA, pairB])}
                    />
                  </div>
                ))
              ))}
          </div>
        </div>
      </div>
      {itemIdToPair && pairingCandidates && (
        <RoundTripsModalPairingColumn
          closePairingMode={() => {
            setItemIdToPair?.(undefined);
            setPairingIndicatorTop(undefined);
          }}
          suggestions={pairingCandidates.suggestions}
          others={pairingCandidates.others}
        />
      )}
    </section>
  );
};

export default RoundTripsModalColumn;
