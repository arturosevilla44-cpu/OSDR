import { skipToken } from '@reduxjs/toolkit/query';
import { isNil } from 'lodash';

import { osrdEditoastApi } from 'common/api/osrdEditoastApi';
import { useInfraID } from 'common/osrdContext';

/**
 * Hook to retrieve an infra item by it's id.
 */
export default function useInfra(infraID?: number) {
  const { data, isLoading, error } = osrdEditoastApi.endpoints.getInfraByInfraId.useQuery(
    !isNil(infraID) ? { infraId: infraID } : skipToken
  );

  return { data, isLoading, error };
}

export function useCurrentInfra() {
  const infraID = useInfraID();
  return useInfra(infraID);
}
