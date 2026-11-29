// @ts-check
// Sorts the views ortho drew into the preview's tabs: one for each kind of view, in
// ortho's order, the levels of a kind shown in its tab one at a time. A view's kind is
// on its SVG's root, `data-kind="physical"`, and a box that opens the view one level
// down links to it, `<a href="physical-view-drone.svg">`; the levels stay within one
// kind. The VS Code preview and the browser preview of `ortho lsp` share this file, and
// the tests read the views of `tests/views/` with it.
(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  // @ts-ignore the preview page has no modules
  else root.orthoLevels = factory();
})(this, function () {
  'use strict';

  /**
   * A view as the preview holds it: the file it is written to, and its SVG, or for a
   * table of requirements its Markdown.
   * @typedef {{ file: string, svg: string, markdown: string }} View
   * @typedef {{ key: string, label: string | undefined, views: View[] }} Group
   */

  /** ortho's kinds of view, in the order it writes them, each with its tab's label. */
  const KINDS = [
    ['use-case', 'Use case'],
    ['logical', 'Logical'],
    ['implementation', 'Implementation'],
    ['physical', 'Physical'],
    ['deployment', 'Deployment'],
    ['process', 'Process'],
    ['requirements', 'Requirements'],
  ];

  /** @type {Record<string, string>} */
  const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };

  /** @param {string} text */
  function unescape(text) {
    return text.replace(/&(#\d+|[a-z]+);/g, (whole, name) =>
      name.startsWith('#') ? String.fromCodePoint(Number(name.slice(1))) : (ENTITIES[name] ?? whole),
    );
  }

  /**
   * The kind of view a view is, or nothing for an SVG from an ortho that does not say.
   * @param {View} view
   */
  function kindOf(view) {
    if (view.markdown) return 'requirements';
    return /^\s*<svg\b[^>]*\sdata-kind="([a-z-]+)"/.exec(view.svg)?.[1];
  }

  /**
   * A view's name as its model declares it: from its SVG's title, `Physical view —
   * Drone (generated from physical.sysml)`, or a table's heading. Nothing when it has
   * neither.
   * @param {View} view
   */
  function viewName(view) {
    if (view.markdown) return /^#\s+(.+)$/m.exec(view.markdown)?.[1].trim();
    const title = /<title>([^<]*)<\/title>/.exec(view.svg)?.[1];
    if (title === undefined) return undefined;
    const at = title.lastIndexOf(' (generated from ');
    return unescape(at < 0 ? title : title.slice(0, at));
  }

  /**
   * The views in tabs: one for each kind, in ortho's order, holding its views in the
   * order given. A view of no known kind, from an older ortho, has a tab of its own,
   * after them.
   * @param {View[]} views
   * @returns {Group[]}
   */
  function groups(views) {
    /** @type {Group[]} */
    const tabs = [];
    for (const [key, label] of KINDS) {
      const of = views.filter((view) => kindOf(view) === key);
      if (of.length > 0) tabs.push({ key, label, views: of });
    }
    for (const view of views) {
      if (kindOf(view) === undefined) tabs.push({ key: `file:${view.file}`, label: undefined, views: [view] });
    }
    return tabs;
  }

  /**
   * The views of a tab one level above `view`: those with a box that opens it.
   * @param {Group} group
   * @param {View} view
   */
  function above(group, view) {
    return group.views.filter((other) => other !== view && other.svg.includes(`<a href="${view.file}">`));
  }

  /**
   * The views at the top of a tab, which no other view of its kind opens; the first of
   * its views, should they open each other round.
   * @param {Group} group
   */
  function tops(group) {
    const found = group.views.filter((view) => above(group, view).length === 0);
    return found.length > 0 ? found : group.views.slice(0, 1);
  }

  /**
   * The files from the top of a tab down to `view`, each opening the next, by the view
   * above declared first.
   * @param {Group} group
   * @param {View} view
   */
  function pathTo(group, view) {
    const path = [view];
    for (let up = above(group, view)[0]; up && !path.includes(up); up = above(group, up)[0]) {
      path.unshift(up);
    }
    return path.map((step) => step.file);
  }

  /**
   * Where a tab stands: the files of `path` from its top down, as far as each is one of
   * its views and opens the next, or else its first view at the top.
   * @param {Group} group
   * @param {string[] | undefined} path
   */
  function place(group, path) {
    /** @type {View[]} */
    const found = [];
    for (const file of path ?? []) {
      const view = group.views.find((v) => v.file === file);
      const last = found.at(-1);
      if (!view || (last ? !above(group, view).includes(last) : !tops(group).includes(view))) break;
      found.push(view);
    }
    return found.length > 0 ? found.map((view) => view.file) : [tops(group)[0].file];
  }

  /**
   * Where a tab stands once the box of `from`'s view that opens `to` is clicked: one
   * level further down the way it came, or else down the path to `to`.
   * @param {Group} group
   * @param {string[]} from
   * @param {string} to
   */
  function down(group, from, to) {
    const view = group.views.find((v) => v.file === to);
    if (!view) return from;
    const last = group.views.find((v) => v.file === from.at(-1));
    return last && above(group, view).includes(last) ? [...from, to] : pathTo(group, view);
  }

  /**
   * A view's name as seen from the view above it: without the lead-in both names share
   * up to a separator, as the mark on a closed box names it. Seen from `Physical view —
   * Survey Drone`, `Physical view — Drone` is `Drone`, and so it is seen from `Physical
   * view`, a name that is the lead-in itself.
   * @param {string} here
   * @param {string} there
   */
  function nameSeenFrom(here, there) {
    let end = -1;
    for (const separator of ['—', '–', ' - ', ':']) {
      for (let at = there.indexOf(separator); at >= 0; at = there.indexOf(separator, at + 1)) {
        const after = at + separator.length;
        const shared = here.startsWith(there.slice(0, after)) || here.trim() === there.slice(0, at).trim();
        if (after > end && shared) end = after;
      }
    }
    const rest = end < 0 ? '' : there.slice(end).trimStart();
    return rest || there;
  }

  return { KINDS, kindOf, viewName, groups, above, tops, pathTo, place, down, nameSeenFrom };
});
