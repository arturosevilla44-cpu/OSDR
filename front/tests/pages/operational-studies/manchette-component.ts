import { expect, type Locator, type Page } from '@playwright/test';

import type { Waypoint } from '../../utils/manchette';
import CommonPage from '../common-page';

class ManchetteComponent extends CommonPage {
  private readonly manchetteMenuButton: Locator;

  private readonly manchetteVisibilityButton: Locator;

  private readonly waypointsList: Locator;

  private readonly waypointsPanel: Locator;

  private readonly waypointItems: Locator;

  private readonly waypointPanelFooter: Locator;

  private readonly waypointCancelButton: Locator;

  private readonly waypointSaveButton: Locator;

  constructor(page: Page) {
    super(page);

    this.manchetteMenuButton = page.getByTestId('manchette-menu-button');
    this.manchetteVisibilityButton = page.getByTestId('manchette-waypoints-visibility-button');
    this.waypointsList = page.getByTestId('waypoint-base-info');
    this.waypointsPanel = page.getByTestId('waypoints-panel-dialog');
    this.waypointItems = page.getByTestId('waypoint-item');
    this.waypointPanelFooter = page.getByTestId('waypoints-panel-footer');
    this.waypointCancelButton = this.waypointPanelFooter.locator('button.cancel');
    this.waypointSaveButton = this.waypointPanelFooter.locator('button.primary');
  }

  private getWaypointNameListLocator(index: number): Locator {
    return this.waypointsList.nth(index).getByTestId('waypoint-name');
  }

  private getWaypointChListLocator(index: number): Locator {
    return this.waypointsList.nth(index).getByTestId('waypoint-ch');
  }

  private getWaypointOffsetListLocator(index: number): Locator {
    return this.waypointsList.nth(index).getByTestId('waypoint-position');
  }

  private getWaypointNamePanelLocator(index: number): Locator {
    return this.waypointItems.nth(index).getByTestId('waypoint-name');
  }

  private getWaypointChPanelLocator(index: number): Locator {
    return this.waypointItems.nth(index).getByTestId('waypoint-ch');
  }

  private getWaypointOffsetPanelLocator(index: number): Locator {
    return this.waypointItems.nth(index).getByTestId('waypoint-point-offset');
  }

  private getWaypointCheckboxLocator(index: number): Locator {
    return this.waypointItems.nth(index).locator('input[type="checkbox"]');
  }

  async openManchettePanel(): Promise<void> {
    await this.manchetteMenuButton.click();
    await expect(this.manchetteVisibilityButton).toBeVisible();
    await this.manchetteVisibilityButton.click();
    await expect(this.waypointsPanel).toBeVisible();
    await expect(this.waypointCancelButton).toBeVisible();
    await expect(this.waypointSaveButton).toBeVisible();
  }

  async closeWaypointPanel(): Promise<void> {
    await this.waypointCancelButton.click();
    await expect(this.waypointsPanel).not.toBeVisible();
  }

  async getWaypointsPanelData(): Promise<Waypoint[]> {
    const count = await this.waypointItems.count();
    const result: Waypoint[] = [];
    for (let waypointIndex = 0; waypointIndex < count; waypointIndex++) {
      const name = (await this.getWaypointNamePanelLocator(waypointIndex).innerText()).trim();
      const ch = (await this.getWaypointChPanelLocator(waypointIndex).innerText()).trim();
      const offsetText = (
        await this.getWaypointOffsetPanelLocator(waypointIndex).innerText()
      ).trim();
      const offset = Number(offsetText.replace(',', '.'));
      const checked = await this.getWaypointCheckboxLocator(waypointIndex).isChecked();

      result.push({ name, ch, offset, checked });
    }
    return result;
  }

  async getWaypointsListData(waypointsListCount: number): Promise<Waypoint[]> {
    const count = await this.waypointsList.count();
    expect(count).toBe(waypointsListCount);
    const result: Waypoint[] = [];
    for (let waypointIndex = 0; waypointIndex < count; waypointIndex++) {
      const name = (await this.getWaypointNameListLocator(waypointIndex).innerText()).trim();
      const ch = (await this.getWaypointChListLocator(waypointIndex).innerText()).trim();
      const offsetText = (
        await this.getWaypointOffsetListLocator(waypointIndex).innerText()
      ).trim();
      const offset = Number(offsetText.replace(',', '.'));

      result.push({ name, ch, offset });
    }
    return result;
  }
}

export default ManchetteComponent;
