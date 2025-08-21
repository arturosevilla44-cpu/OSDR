import { expect } from '@playwright/test';

import type {
  Scenario,
  Project,
  Study,
  Infra,
  TrainSchedule,
  PacedTrain,
} from 'common/api/osrdEditoastApi';

import { timetableItemProjectName, timetableItemStudyName } from './assets/constants/project-const';
import {
  ADDED_EXCEPTION_MENU_BUTTONS,
  CONFORM_ACTIVE_OCCURRENCE_MENU_BUTTONS,
  EXCEPTION_ACTIVE_OCCURRENCE_MENU_BUTTONS,
} from './assets/paced-train/const';
import test from './logging-fixture';
import ManchetteComponent from './pages/operational-studies/manchette-component';
import PacedTrainSection from './pages/operational-studies/paced-train-section';
import ScenarioPage from './pages/operational-studies/scenario-page';
import ScenarioTimetableSection from './pages/operational-studies/scenario-timetable-section';
import OpSimulationResultPage from './pages/operational-studies/simulation-results-page';
import { generateUniqueName, waitForInfraStateToBeCached } from './utils';
import { getInfra, getProject, getStudy } from './utils/api-utils';
import readJsonFile from './utils/file-utils';
import {
  expectedWaypointsListData,
  expectedWaypointsPanelData,
  verifyWaypointsData,
} from './utils/manchette';
import { sendPacedTrains } from './utils/paced-train';
import createScenario from './utils/scenario';
import { deleteScenario } from './utils/teardown-utils';
import sendTrainSchedules from './utils/train-schedule';
import type {
  CommonTranslations,
  ManageTimetableItemTranslations,
  TimetableFilterTranslations,
} from './utils/types';

const frManageTimetableItemTranslations: ManageTimetableItemTranslations = readJsonFile<{
  manageTimetableItem: ManageTimetableItemTranslations;
}>('public/locales/fr/operational-studies.json').manageTimetableItem;

const frScenarioTranslations: TimetableFilterTranslations = readJsonFile<{
  main: TimetableFilterTranslations;
}>('public/locales/fr/operational-studies.json').main;

const frCommonTranslations: CommonTranslations = readJsonFile('public/locales/fr/translation.json');
const frTranslations = {
  ...frManageTimetableItemTranslations,
  ...frScenarioTranslations,
  ...frCommonTranslations,
};

const trainSchedulesJson = readJsonFile<TrainSchedule[]>(
  './tests/assets/train-schedule/train_schedules.json'
);
const pacedTrainsJson = readJsonFile<PacedTrain[]>('./tests/assets/paced-train/paced_trains.json');

test.skip(
  ({ browserName }) => browserName !== 'chromium',
  'Limit to Chromium for GitHub snapshots storage optimization'
);
test.describe('GET & Manchette', () => {
  test.slow();
  test.use({ viewport: { width: 1920, height: 1080 } });

  let simulationResultPage: OpSimulationResultPage;
  let scenarioTimetableSection: ScenarioTimetableSection;
  let scenarioPage: ScenarioPage;
  let pacedTrainSection: PacedTrainSection;
  let manchetteComponent: ManchetteComponent;

  let project: Project;
  let study: Study;
  let scenarioItems: Scenario;
  let infra: Infra;

  test.beforeAll('Fetch project, study and infrastructure', async () => {
    project = await getProject(timetableItemProjectName);
    study = await getStudy(project.id, timetableItemStudyName);
    infra = await getInfra();
    scenarioItems = (
      await createScenario(
        generateUniqueName('edit-train-scenario'),
        project.id,
        study.id,
        infra.id
      )
    ).scenario;
    await sendTrainSchedules(
      scenarioItems.timetable_id,
      JSON.parse(JSON.stringify(trainSchedulesJson.slice(20, 21)))
    );
    await sendPacedTrains(
      scenarioItems.timetable_id,
      JSON.parse(JSON.stringify(pacedTrainsJson.slice(6, 7)))
    );
  });

  test.beforeEach(
    'Setup project, study, infra and create scenario with timetableItems',
    async ({ page }) => {
      [
        simulationResultPage,
        scenarioTimetableSection,
        scenarioPage,
        pacedTrainSection,
        manchetteComponent,
      ] = [
        new OpSimulationResultPage(page),
        new ScenarioTimetableSection(page),
        new ScenarioPage(page),
        new PacedTrainSection(page),
        new ManchetteComponent(page),
      ];

      await page.goto(
        `/operational-studies/projects/${project.id}/studies/${study.id}/scenarios/${scenarioItems.id}`
      );
      await scenarioPage.removeViteOverlay();
      await waitForInfraStateToBeCached(infra.id);
    }
  );

  test.afterAll('Delete the created scenario', async () => {
    await deleteScenario(project.id, study.id, scenarioItems.name);
  });

  test('Get', async () => {
    await scenarioTimetableSection.projectTrain(0);
    await simulationResultPage.selectAllSpaceTimeChartCheckboxes();
    await scenarioPage.toggleTrainList();
    await expect(simulationResultPage.manchetteSpaceTimeChart).toHaveScreenshot(
      'TrainSchedule-Space-Time-Chart.png'
    );

    await scenarioPage.toggleTrainList(false);
    await pacedTrainSection.projectPacedTrain(0);
    await scenarioPage.toggleTrainList();
    await expect(simulationResultPage.manchetteSpaceTimeChart).toHaveScreenshot(
      'PacedTrain-Space-Time-Chart.png'
    );

    await scenarioPage.toggleTrainList(false);
    await pacedTrainSection.checkOccurrenceMenuIcon(0);
    await pacedTrainSection.checkOccurrenceActionMenu({
      occurrenceIndex: 0,
      expectedButtons: CONFORM_ACTIVE_OCCURRENCE_MENU_BUTTONS,
      translations: frTranslations,
    });
    await pacedTrainSection.clickOccurrenceMenuButton('project');
    await scenarioPage.toggleTrainList();
    await expect(simulationResultPage.manchetteSpaceTimeChart).toHaveScreenshot(
      'FirstOccurrence-Space-Time-Chart.png'
    );

    await scenarioPage.toggleTrainList(false);
    await pacedTrainSection.checkOccurrenceMenuIcon(1);
    await pacedTrainSection.checkOccurrenceActionMenu({
      occurrenceIndex: 1,
      expectedButtons: EXCEPTION_ACTIVE_OCCURRENCE_MENU_BUTTONS,
      translations: frTranslations,
    });
    await pacedTrainSection.clickOccurrenceMenuButton('project');
    await scenarioPage.toggleTrainList();
    await expect(simulationResultPage.manchetteSpaceTimeChart).toHaveScreenshot(
      'SecondOccurrence-Space-Time-Chart.png'
    );
    await scenarioPage.toggleTrainList(false);
    await pacedTrainSection.checkOccurrenceMenuIcon(4);
    await pacedTrainSection.checkOccurrenceActionMenu({
      occurrenceIndex: 4,
      expectedButtons: ADDED_EXCEPTION_MENU_BUTTONS,
      translations: frTranslations,
    });
    await pacedTrainSection.clickOccurrenceMenuButton('project');
    await scenarioPage.toggleTrainList();
    await expect(simulationResultPage.manchetteSpaceTimeChart).toHaveScreenshot(
      'ThirdOccurrence-Space-Time-Chart.png'
    );
  });
  test('Manchette', async () => {
    await scenarioTimetableSection.projectTrain(0);
    await scenarioPage.toggleTrainList();
    const actualWaypointsListData = await manchetteComponent.getWaypointsListData(4);
    verifyWaypointsData(actualWaypointsListData, expectedWaypointsListData);
    await manchetteComponent.openManchettePanel();

    const actualWaypointsPanelData = await manchetteComponent.getWaypointsPanelData();
    verifyWaypointsData(actualWaypointsPanelData, expectedWaypointsPanelData);
    await manchetteComponent.closeWaypointPanel();
    await scenarioPage.toggleTrainList(false);
    await pacedTrainSection.projectPacedTrain(0);
    await manchetteComponent.openManchettePanel();
    await scenarioPage.toggleTrainList();
  });
});
