// @ts-check
// How large the preview draws a diagram. A view opens at Fit, the whole diagram in the
// panel, enlarged up to 150% if it is small; the picker in the header gives a size instead, and
// Ctrl+wheel, or a pinch, which arrives as one, zooms around the pointer. A click on the
// background switches between Fit and actual size, the size the SVG is written at. The
// tests read this file too.
(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  // @ts-ignore the preview page has no modules
  else root.orthoZoom = factory();
})(this, function () {
  'use strict';

  /**
   * A zoom as the preview keeps it for a view: Fit, or a scale, 1 being actual size.
   * @typedef {'fit' | number} Zoom
   * @typedef {{ width: number, height: number }} Size
   * @typedef {{ left: number, top: number, width: number, height: number }} Box
   */

  /** The smallest and the largest scale, Fit's included. */
  const MIN = 0.1;
  const MAX = 4;
  /**
   * The most Fit enlarges a small diagram by. At it ortho's smallest text, 9 px, is as
   * large as VS Code's own, 13 px; further, a small view only grows oversized.
   */
  const FIT_MAX = 1.5;
  /** The sizes the picker offers beside Fit. */
  const SIZES = [0.5, 0.75, 1, 1.5, 2, 3, 4];
  /**
   * The most a single wheel event zooms by, as a wheel's `deltaY`. A pinch sends many
   * small ones, each zooming by e^(−deltaY / 100) as the browser's own pinch zoom does;
   * a mouse wheel sends one large one a notch, which this keeps to about 10%.
   */
  const NOTCH = 10;

  /** @param {number} scale */
  function clamp(scale) {
    return Math.min(MAX, Math.max(MIN, scale));
  }

  /**
   * The scale that shows the whole of a diagram of `size` in `room`, enlarging a small
   * one up to 150%.
   * @param {Size} size
   * @param {Size} room
   */
  function fit(size, room) {
    if (!(size.width > 0 && size.height > 0)) return 1;
    return clamp(Math.min(room.width / size.width, room.height / size.height, FIT_MAX));
  }

  /**
   * The scale after a Ctrl+wheel event, or a pinch, at `scale`.
   * @param {number} scale
   * @param {number} deltaY
   * @param {number} [deltaMode] 0 for pixels, 1 for lines, 2 for pages
   */
  function wheel(scale, deltaY, deltaMode = 0) {
    const pixels = deltaY * (deltaMode === 1 ? 16 : deltaMode === 2 ? 800 : 1);
    const step = Math.max(-NOTCH, Math.min(NOTCH, pixels));
    return clamp(scale * Math.exp(-step / 100));
  }

  /**
   * How far to scroll, after a diagram drawn in `before` is redrawn in `after`, for the
   * point of it under `point` to stay under it.
   * @param {{ x: number, y: number }} point
   * @param {Box} before
   * @param {Box} after
   */
  function keep(point, before, after) {
    const x = before.width > 0 ? (point.x - before.left) / before.width : 0;
    const y = before.height > 0 ? (point.y - before.top) / before.height : 0;
    return { x: after.left + x * after.width - point.x, y: after.top + y * after.height - point.y };
  }

  /** A scale as the picker shows it: `150%`. @param {number} scale */
  function label(scale) {
    return `${Math.round(scale * 100)}%`;
  }

  /**
   * The picker's choices for a view at `zoom`: Fit, then the sizes, with the scale a
   * wheel left it at among them when it is none of them.
   * @param {Zoom} zoom
   * @returns {{ value: string, label: string, selected: boolean }[]}
   */
  function choices(zoom) {
    const scales = [...SIZES];
    if (typeof zoom === 'number' && !SIZES.some((size) => label(size) === label(zoom))) {
      scales.push(zoom);
      scales.sort((a, b) => a - b);
    }
    return [
      { value: 'fit', label: 'Fit', selected: zoom === 'fit' },
      ...scales.map((scale) => ({
        value: String(scale),
        label: label(scale),
        selected: typeof zoom === 'number' && label(scale) === label(zoom),
      })),
    ];
  }

  /**
   * What a click on the background turns `zoom` to: actual size from Fit, else Fit.
   * @param {Zoom} zoom
   * @returns {Zoom}
   */
  function toggled(zoom) {
    return zoom === 'fit' ? 1 : 'fit';
  }

  return { MIN, MAX, FIT_MAX, SIZES, clamp, fit, wheel, keep, label, choices, toggled };
});
