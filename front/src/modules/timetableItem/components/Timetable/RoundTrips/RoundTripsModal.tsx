import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { Button } from '@osrd-project/ui-core';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';

import useTimetableItemsWithPathOps from 'applications/operationalStudies/hooks/useTimetableItemsWithPathOps';
import { checkRoundTripCompatible } from 'applications/operationalStudies/utils';
import type { TimetableItem, TimetableItemId } from 'reducers/osrdconf/types';
import useModalFocusTrap from 'utils/hooks/useModalFocusTrap';
import { isPacedTrainId } from 'utils/trainId';
import { mapBy } from 'utils/types';

import RoundTripsModalColumn from './RoundTripsModalColumn';
import formatPairingItems from './utils';
import type { PairingItem, RoundTripsColumnPair } from '../types';

type RoundTripsModalProps = {
  roundTripsModalIsOpen: boolean;
  setRoundTripsModalIsOpen: (isOpen: boolean) => void;
  infraId: number;
  timetableItems: TimetableItem[];
};

const RoundTripsModal = ({
  roundTripsModalIsOpen,
  setRoundTripsModalIsOpen,
  infraId,
  timetableItems,
}: RoundTripsModalProps) => {
  const { t } = useTranslation('operational-studies', {
    keyPrefix: 'main',
  });
  const { t: commonT } = useTranslation('translation', {
    keyPrefix: 'common',
  });

  const modalRef = useRef<HTMLDialogElement>(null);

  const [pairingItems, setPairingItems] = useState<PairingItem[]>([]);
  const [itemIdToPair, setItemIdToPair] = useState<TimetableItemId>();

  const timetableItemsWithOps = useTimetableItemsWithPathOps(infraId, timetableItems);

  const timetableItemsWithOpsById = useMemo(
    () => mapBy(timetableItemsWithOps, 'id'),
    [timetableItemsWithOps]
  );

  const pairingItemsById = useMemo(() => mapBy(pairingItems, 'id'), [pairingItems]);

  const roundTripsPairingItems: RoundTripsColumnPair[] = useMemo(() => {
    if (pairingItems.length === 0) return [];

    return pairingItems.reduce<RoundTripsColumnPair[]>((acc, pairingItemA) => {
      if (
        pairingItemA.status !== 'roundTrips' ||
        acc.some(
          ({ pair: [pairA, pairB] }) => pairA.id === pairingItemA.id || pairB.id === pairingItemA.id
        )
      )
        return acc;

      const timetableItemA = timetableItemsWithOpsById.get(pairingItemA.id)!;
      const timetableItemB = timetableItemsWithOpsById.get(pairingItemA.pairedItemId)!;
      const pairingItemB = pairingItemsById.get(pairingItemA.pairedItemId)!;
      const isValid = checkRoundTripCompatible(timetableItemA, timetableItemB);

      acc.push({ pair: [pairingItemA, pairingItemB], isValid });
      return acc;
    }, []);
  }, [pairingItems]);

  const getPairingCandidates = useCallback(
    (itemId: TimetableItemId) =>
      timetableItemsWithOps
        .values()
        .filter(
          // We only want to see the same type of timetable items in the list
          (item) => item.id !== itemId && isPacedTrainId(item.id) === isPacedTrainId(itemId)
        )
        .reduce<{
          suggestions: PairingItem[];
          others: PairingItem[];
        }>(
          (acc, candidate) => {
            const matchingPairingItem = pairingItemsById.get(candidate.id)!;
            const timetableItemToPair = timetableItemsWithOpsById.get(itemId)!;

            if (checkRoundTripCompatible(timetableItemToPair, candidate)) {
              acc.suggestions.push(matchingPairingItem);
            } else {
              acc.others.push(matchingPairingItem);
            }
            return acc;
          },
          { suggestions: [], others: [] }
        ),
    [timetableItemsWithOps, timetableItemsWithOpsById, pairingItemsById, itemIdToPair]
  );

  const openModal = () => {
    modalRef.current?.showModal();
  };

  const closeModal = () => {
    modalRef.current?.close();
    setRoundTripsModalIsOpen(false);
  };

  useModalFocusTrap(modalRef, closeModal);

  // TODO : Handle format with pairing items when back is ready in issue https://github.com/OpenRailAssociation/osrd/issues/12376
  useEffect(() => {
    setPairingItems(formatPairingItems(timetableItemsWithOps, t));
  }, [timetableItemsWithOps, t]);

  useEffect(() => {
    if (roundTripsModalIsOpen) {
      openModal();
    }
  }, [roundTripsModalIsOpen]);

  return (
    <dialog ref={modalRef} className="round-trips-modal">
      <div className="round-trips-modal-header">
        <h1 className="title">{t('roundTripsModal.roundTripsManagement')}</h1>
      </div>
      <div className={cx('round-trips-modal-body', { 'pairing-body': !!itemIdToPair })}>
        <RoundTripsModalColumn
          type="todo"
          pairingItems={pairingItems.filter((item) => item.status === 'todo')}
          setPairingItems={setPairingItems}
          itemIdToPair={itemIdToPair}
          setItemIdToPair={setItemIdToPair}
          getPairingCandidates={getPairingCandidates}
          timetableItemsById={timetableItemsWithOpsById}
          pairingItemsById={pairingItemsById}
        />
        <RoundTripsModalColumn
          type="oneWays"
          pairingItems={pairingItems.filter((item) => item.status === 'oneWays')}
          setPairingItems={setPairingItems}
          hideColumn={!!itemIdToPair}
        />
        <RoundTripsModalColumn
          type="roundTrips"
          pairingItems={roundTripsPairingItems}
          setPairingItems={setPairingItems}
          hideColumn={!!itemIdToPair}
        />
      </div>
      <div className="round-trips-modal-footer">
        <Button label={commonT('cancel')} variant="Cancel" size="medium" onClick={closeModal} />
        <Button label={commonT('saveEdits')} variant="Primary" size="medium" onClick={closeModal} />
      </div>
    </dialog>
  );
};

export default RoundTripsModal;
