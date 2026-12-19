// How large the preview draws a diagram, with media/zoom.js: Fit, the sizes the picker
// offers, Ctrl+wheel and a pinch, and the point under the pointer kept where it is.
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const zoom = require('../media/zoom');

test('fits the whole diagram, enlarging a small one up to 150%', () => {
  // The Milk system, 344 by 379, in a panel with 500 by 500 to spare: its height decides.
  assert.equal(zoom.fit({ width: 344, height: 379 }, { width: 500, height: 500 }), 500 / 379);
  // With 766 by 700 to spare it would fill 185%, but Fit stops at 150%.
  assert.equal(zoom.FIT_MAX, 1.5);
  assert.equal(zoom.fit({ width: 344, height: 379 }, { width: 766, height: 700 }), 1.5);
  // A wide one in a narrow panel: its width decides, and it shrinks.
  assert.equal(zoom.fit({ width: 1000, height: 500 }, { width: 400, height: 800 }), 0.4);
  // A panel too small for anything still shows the diagram, at the smallest scale.
  assert.equal(zoom.fit({ width: 900, height: 600 }, { width: 10, height: 0 }), zoom.MIN);
  // An SVG without a size is drawn at its own.
  assert.equal(zoom.fit({ width: 0, height: 0 }, { width: 800, height: 600 }), 1);
});

test('zooms a mouse wheel about a tenth a notch, and a pinch as far as the fingers go', () => {
  const notchIn = zoom.wheel(1, -100);
  const notchOut = zoom.wheel(1, 100);
  assert.ok(notchIn > 1.1 && notchIn < 1.11, `${notchIn}`);
  assert.ok(notchOut > 0.9 && notchOut < 0.91, `${notchOut}`);
  // A line of a wheel that counts in lines is as far as a notch.
  assert.equal(zoom.wheel(1, 3, 1), notchOut);
  // A pinch sends small steps, each zooming by e^(−deltaY / 100); three make one.
  const pinched = zoom.wheel(zoom.wheel(zoom.wheel(1, -2), -2), -2);
  assert.ok(Math.abs(pinched - Math.exp(0.06)) < 1e-12, `${pinched}`);
  // No wheel zooms past the smallest or the largest scale.
  assert.equal(zoom.wheel(zoom.MAX, -100), zoom.MAX);
  assert.equal(zoom.wheel(zoom.MIN, 100), zoom.MIN);
});

test('keeps the point under the pointer where it is', () => {
  // The diagram doubles from its top left corner at (100, 50); the pointer is at
  // (300, 250), a quarter and a third of the way in. After the zoom that point is at
  // (500, 450): the page scrolls 200 right and 200 down to bring it back.
  const before = { left: 100, top: 50, width: 800, height: 600 };
  const after = { left: 100, top: 50, width: 1600, height: 1200 };
  assert.deepEqual(zoom.keep({ x: 300, y: 250 }, before, after), { x: 200, y: 200 });
  // A centred diagram that grows to each side keeps its middle without scrolling.
  const centred = { left: 300, top: 50, width: 400, height: 300 };
  const grown = { left: 100, top: 50, width: 800, height: 600 };
  assert.deepEqual(zoom.keep({ x: 500, y: 50 }, centred, grown), { x: 0, y: 0 });
});

test('offers Fit and the sizes, and the size a wheel left among them', () => {
  const labels = (/** @type {any} */ at) => zoom.choices(at).map((c) => `${c.label}${c.selected ? '*' : ''}`);
  assert.deepEqual(labels('fit'), ['Fit*', '50%', '75%', '100%', '150%', '200%', '300%', '400%']);
  assert.deepEqual(labels(1), ['Fit', '50%', '75%', '100%*', '150%', '200%', '300%', '400%']);
  assert.deepEqual(labels(1.37), ['Fit', '50%', '75%', '100%', '137%*', '150%', '200%', '300%', '400%']);
  // A scale a hair from one of the sizes is shown as that size, not twice.
  assert.deepEqual(labels(0.4999), ['Fit', '50%*', '75%', '100%', '150%', '200%', '300%', '400%']);
  assert.equal(zoom.choices(1.37).find((c) => c.selected)?.value, '1.37');
});

test('a click on the background switches between Fit and actual size', () => {
  assert.equal(zoom.toggled('fit'), 1);
  assert.equal(zoom.toggled(1), 'fit');
  assert.equal(zoom.toggled(2.5), 'fit');
});
