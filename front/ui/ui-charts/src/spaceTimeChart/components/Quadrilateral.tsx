import { useCallback } from 'react';

import { useDraw, usePicking } from '../hooks/useCanvas';
import type { DataPoint, DrawingFunction, PickingDrawingFunction, PickingElement } from '../lib/types';

export type QuadrilaterPickingElement = PickingElement & {
  type: 'quadrilater';
  id: string;
};

export function isConflictPickingElement(
  element: PickingElement
): element is QuadrilaterPickingElement {
  return element.type === 'quadrilater';
}

export type QuadrilateralProps = {
  id: string;
  vertices: [DataPoint, DataPoint, DataPoint, DataPoint];
  style: {
    backgroundColor: string;
    borderColor: string;
    borderWidth: number;
  };
};

/**
 * Draws a quadrilateral in the space time chart
 * Position correspond to each point of the quadrilateral
 *
 *      vertices[0]   ________ vertices[1]
 *                  /        /
 *     vertices[3] /________/ vertices[2]
 *
 */
export const Quadrilateral = ({ id, vertices, style }: QuadrilateralProps) => {
  const drawRegion = useCallback<DrawingFunction>(
    (ctx, { getSpacePixel, getTimePixel }) => {
      ctx.save();

      ctx.fillStyle = style.backgroundColor ?? 'lightblue';
      ctx.strokeStyle = style.borderColor ?? 'lightblue';
      ctx.lineWidth = style.borderWidth ?? 1;

      ctx.beginPath();
      vertices.forEach((dataPoint) => {
        ctx.lineTo(getTimePixel(dataPoint.time), getSpacePixel(dataPoint.position));
      });
      ctx.closePath();

      ctx.fill();
      ctx.stroke();
      ctx.restore();
    },
    [vertices, style]
  );
  useDraw('background', drawRegion);

  const drawPicking = useCallback<PickingDrawingFunction>(
      (imageData, { registerPickingElement, getTimePixel, getSpacePixel }, scalingRatio) => {
        const x = getTimePixel(conflict.timeStart);
        const y = getSpacePixel(conflict.spaceStart);
        const width = getTimePixel(conflict.timeEnd) - x;
        const height = getSpacePixel(conflict.spaceEnd) - y;
        const border = BORDERS[0].size;

        const pickingElement: QuadrilaterPickingElement = { type: 'quadrilater', id };
        const index = registerPickingElement(pickingElement);
        const color = hexToRgb(indexToColor(index));

        drawAliasedRect(
          imageData,
          { x: x - border, y: y - border },
          width + 2 * border,
          height + 2 * border,
          color,
          scalingRatio
        );
      },
      [id, vertices]
    );
    usePicking('paths', drawPicking);

  return null;
};
