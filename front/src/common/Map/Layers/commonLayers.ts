import type { Geometry } from 'geojson';
import type {
  SymbolLayerSpecification,
  LineLayerSpecification,
  CircleLayerSpecification,
} from 'react-map-gl/maplibre';

import type { Theme, OmitLayer } from 'types';

export function trackNameLayer(
  colors: Theme,
  highlightedArea: Geometry | undefined = undefined
): OmitLayer<SymbolLayerSpecification> {
  return {
    type: 'symbol',
    layout: {
      'text-font': ['Roboto Condensed'],
      'symbol-placement': 'line',
      'text-offset': [0, -0.5],
      'text-size': ['interpolate', ['exponential', 2], ['zoom'], 11, 11, 22, 30],
      // [jacomyal]
      // According to TS types, 'text-allow-overlap' should be a boolean or
      // nothing. But I don't dare yet to switch it.
      // eslint-disable-next-line
      // @ts-ignore
      'text-allow-overlap': {
        stops: [
          [13.5, false],
          [14, true],
        ],
      },
    },
    paint: {
      'text-color': highlightedArea
        ? ['case', ['within', highlightedArea], colors.trackname.text, colors.muted.color]
        : colors.trackname.text,
      'text-halo-width': 2,
      'text-halo-color': highlightedArea
        ? ['case', ['within', highlightedArea], colors.trackname.halo, colors.muted.color]
        : colors.trackname.halo,
      'text-halo-blur': 1,
    },
  };
}

export function lineNameLayer(
  colors: Theme,
  highlightedArea: Geometry | undefined = undefined
): OmitLayer<SymbolLayerSpecification> {
  return {
    type: 'symbol',
    layout: {
      'text-field': '{line_name}',
      'text-font': ['Roboto Condensed'],
      'text-offset': [0, 0.75],
      'text-size': ['interpolate', ['exponential', 2], ['zoom'], 11, 10, 22, 30],
      'symbol-placement': 'line',
      'symbol-spacing': 500,
    },
    paint: {
      'text-color': highlightedArea
        ? ['case', ['within', highlightedArea], colors.linename.text, colors.muted.color]
        : colors.linename.text,
      'text-halo-width': 2,
      'text-halo-color': colors.linename.halo,
      'text-halo-blur': 1,
    },
  };
}

export function lineNumberLayer(
  colors: Theme,
  highlightedArea: Geometry | undefined = undefined
): OmitLayer<SymbolLayerSpecification> {
  return {
    type: 'symbol',
    minzoom: 11,
    layout: {
      'text-font': ['Roboto Condensed'],
      'text-offset': [-5, 0.75],
      'text-size': ['interpolate', ['exponential', 2], ['zoom'], 11, 10, 22, 30],
      'symbol-placement': 'line',
      'symbol-spacing': 500,
    },
    paint: {
      'text-color': highlightedArea
        ? ['case', ['within', highlightedArea], colors.line.text, colors.muted.color]
        : colors.line.text,
      'text-halo-width': 2,
      'text-halo-color': colors.line.halo,
      'text-halo-blur': 2,
    },
  };
}

export function hoverLayer(): OmitLayer<LineLayerSpecification> {
  return {
    type: 'line',
    paint: {
      'line-color': '#ffb612',
      'line-width': 3,
    },
  };
}

export function hoverCircleLayer(): OmitLayer<CircleLayerSpecification> {
  return {
    type: 'circle',
    paint: {
      'circle-color': '#ffb612',
      'circle-radius': 5,
    },
  };
}

export function selectedLayer(): Omit<LineLayerSpecification, 'source'> {
  return {
    id: 'selectedLayer',
    type: 'line',
    paint: {
      'line-color': '#ffb612',
      'line-width': 3,
    },
  };
}

export function selectedCircleLayer(): Omit<CircleLayerSpecification, 'source'> {
  return {
    id: 'selectedLayer',
    type: 'circle',
    paint: {
      'circle-color': '#ffb612',
      'circle-radius': 5,
    },
  };
}
