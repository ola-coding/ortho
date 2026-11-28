// The preview pages sort the views into a tab for each kind, and show a kind's levels
// in its tab, with media/levels.js. These tests sort views written for them, and the
// views ortho draws of tests/views/.
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const levels = require('../media/levels');
const { runOrtho } = require('../src/ortho');

const repository = path.resolve(__dirname, '..', '..', '..');

/**
 * A view as the preview holds it: an SVG of `kind`, named `name`, with a box linking
 * to each of `opens`.
 * @param {string} file @param {string | undefined} kind @param {string} name @param {string[]} [opens]
 */
function view(file, kind, name, opens = []) {
  const marked = kind ? ` data-kind="${kind}"` : '';
  const links = opens.map((other) => `<a href="${other}"><title>Open</title></a>`).join('');
  return { file, svg: `<svg${marked} xmlns="http://www.w3.org/2000/svg">\n  <title>${name} (generated from model.sysml)</title>${links}</svg>`, markdown: '' };
}

const system = view('system.svg', 'physical', 'Physical view — Survey Drone', ['drone.svg', 'ground.svg']);
const drone = view('drone.svg', 'physical', 'Physical view — Drone', ['radio.svg']);
const ground = view('ground.svg', 'physical', 'Physical view — Ground station');
const radio = view('radio.svg', 'physical', 'Physical view — Radio');
const logical = view('logical.svg', 'logical', 'Logical view');
const table = { file: 'requirements.md', svg: '', markdown: '# Requirements — Survey Drone\n\nText.\n' };

test('gives each kind of view one tab, in the order ortho writes them', () => {
  const tabs = levels.groups([table, system, drone, logical, ground, radio]);
  assert.deepEqual(
    tabs.map((tab) => [tab.label, tab.views.map((v) => v.file)]),
    [
      ['Logical', ['logical.svg']],
      ['Physical', ['system.svg', 'drone.svg', 'ground.svg', 'radio.svg']],
      ['Requirements', ['requirements.md']],
    ],
  );
});

test('gives a view of no kind, from an older ortho, a tab of its own', () => {
  const old = [view('a.svg', undefined, 'A'), view('b.svg', undefined, 'B')];
  assert.deepEqual(
    levels.groups(old).map((tab) => [tab.key, tab.label]),
    [
      ['file:a.svg', undefined],
      ['file:b.svg', undefined],
    ],
  );
});

test('starts a tab at the top of its kind, and walks down and up its levels', () => {
  const [physical] = levels.groups([system, drone, ground, radio]);
  assert.deepEqual(levels.tops(physical), [system]);
  assert.deepEqual(levels.place(physical, undefined), ['system.svg']);
  assert.deepEqual(levels.down(physical, ['system.svg'], 'drone.svg'), ['system.svg', 'drone.svg']);
  assert.deepEqual(levels.down(physical, ['system.svg', 'drone.svg'], 'radio.svg'), ['system.svg', 'drone.svg', 'radio.svg']);
  // Asked for a view straight away, the tab finds the way down to it.
  assert.deepEqual(levels.down(physical, ['system.svg'], 'radio.svg'), ['system.svg', 'drone.svg', 'radio.svg']);
  assert.deepEqual(levels.pathTo(physical, ground), ['system.svg', 'ground.svg']);
});

test('keeps where a tab stands as far as its views still lead there', () => {
  const [physical] = levels.groups([system, drone, ground, radio]);
  assert.deepEqual(levels.place(physical, ['system.svg', 'drone.svg', 'radio.svg']), ['system.svg', 'drone.svg', 'radio.svg']);
  // A view gone, or no longer opened by the one above, ends the path there.
  assert.deepEqual(levels.place(physical, ['system.svg', 'gone.svg', 'radio.svg']), ['system.svg']);
  assert.deepEqual(levels.place(physical, ['system.svg', 'radio.svg']), ['system.svg']);
  assert.deepEqual(levels.place(physical, ['drone.svg']), ['system.svg']);
});

test('offers every view at the top of a kind that has several', () => {
  const scenarios = [view('brew.svg', 'process', 'Brew'), view('descale.svg', 'process', 'Descale')];
  const [process] = levels.groups(scenarios);
  assert.deepEqual(
    levels.tops(process).map((v) => v.file),
    ['brew.svg', 'descale.svg'],
  );
  assert.deepEqual(levels.place(process, ['descale.svg']), ['descale.svg']);
});

test('reads a view’s name from its title, and a table’s from its heading', () => {
  assert.equal(levels.viewName(system), 'Physical view — Survey Drone');
  assert.equal(levels.viewName(view('a.svg', 'logical', 'Tea &amp; coffee &#171;view&#187;')), 'Tea & coffee «view»');
  assert.equal(levels.viewName(table), 'Requirements — Survey Drone');
  assert.equal(levels.viewName({ file: 'x.svg', svg: '<svg></svg>', markdown: '' }), undefined);
});

test('names a view without the lead-in it shares with the view above, as ortho does', () => {
  const here = 'Physical view — Survey Drone';
  assert.equal(levels.nameSeenFrom(here, 'Physical view — Drone'), 'Drone');
  assert.equal(levels.nameSeenFrom('Physical view — Drone', 'Physical view — Drone propulsion'), 'Drone propulsion');
  assert.equal(levels.nameSeenFrom('Logical view', 'Logical view — Prepare water'), 'Prepare water');
  assert.equal(levels.nameSeenFrom('Fysisk vy: Drönare', 'Fysisk vy: Radio'), 'Radio');
  assert.equal(levels.nameSeenFrom('Hardware - Drone', 'Hardware - Radio'), 'Radio');
  assert.equal(levels.nameSeenFrom('Wi-Fi router', 'Wi-Fi antenna'), 'Wi-Fi antenna');
  assert.equal(levels.nameSeenFrom('Drone hardware', 'Physical view — Radio'), 'Physical view — Radio');
  assert.equal(levels.nameSeenFrom('Physical view: Drone', 'Physical view:'), 'Physical view:');
});

const ortho = process.env.ORTHO_BIN;

test('sorts the views ortho draws of tests/views into tabs and levels', { skip: !ortho && 'set ORTHO_BIN' }, async () => {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'ortho-levels-'));
  const run = await runOrtho(String(ortho), path.join(repository, 'tests', 'views'), out, 'light');
  assert.equal(run.code, 0, run.stderr);
  const views = fs
    .readdirSync(out)
    .filter((file) => file.endsWith('.svg'))
    .sort()
    .map((file) => ({ file, svg: fs.readFileSync(path.join(out, file), 'utf8'), markdown: '' }));
  const tabs = levels.groups(views);
  assert.deepEqual(
    tabs.map((tab) => tab.label),
    ['Use case', 'Logical', 'Implementation', 'Physical', 'Deployment', 'Process'],
  );
  const tab = (/** @type {string} */ label) => /** @type {any} */ (tabs.find((t) => t.label === label));
  const tops = (/** @type {string} */ label) => levels.tops(tab(label)).map((/** @type {any} */ v) => v.file);
  assert.deepEqual(tops('Physical'), ['product.svg']);
  assert.deepEqual(levels.place(tab('Physical'), ['product.svg', 'product-n.svg']), ['product.svg', 'product-n.svg']);
  assert.deepEqual(tops('Implementation'), ['software.svg']);
  // Three function trees side by side, the narrow branch one level below its tree.
  assert.deepEqual(tops('Logical'), ['a-package-and-a-tree.svg', 'refined-functions.svg', 'wide-root.svg']);
  assert.deepEqual(levels.down(tab('Logical'), ['wide-root.svg'], 'narrow.svg'), ['wide-root.svg', 'narrow.svg']);
});
