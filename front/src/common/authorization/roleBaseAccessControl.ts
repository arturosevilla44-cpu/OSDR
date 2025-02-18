import type { BuiltinRole } from 'common/api/osrdEditoastApi';

export type RequiredUserRolesFor = {
  VIEWS: {
    OPERATIONAL_STUDIES: BuiltinRole[];
    STDCM: BuiltinRole[];
    INFRA_EDITOR: BuiltinRole[];
    MAP: BuiltinRole[];
    ROLLING_STOCK_EDITOR: BuiltinRole[];
  };
  USER_PROFILE: {
    STDCM: BuiltinRole[];
    OPERATIONAL_STUDIES: BuiltinRole[];
  };
  FEATURES: {
    ACCESS_STDCM_DEBUG: BuiltinRole[];
    CREATE_NEW_PROJECT_STUDY_SCENARIO: BuiltinRole[];
  };
};

export const REQUIRED_USER_ROLES_FOR: RequiredUserRolesFor = {
  VIEWS: {
    STDCM: ['LMR'],
    OPERATIONAL_STUDIES: ['EEx'],
    INFRA_EDITOR: ['EEx'],
    MAP: ['EEx', 'LMR'],
    ROLLING_STOCK_EDITOR: ['EEx'],
  },
  USER_PROFILE: {
    STDCM: ['LMR'],
    OPERATIONAL_STUDIES: ['EEx'],
  },
  FEATURES: {
    ACCESS_STDCM_DEBUG: ['Admin'],
    CREATE_NEW_PROJECT_STUDY_SCENARIO: ['EEx'],
  },
};
