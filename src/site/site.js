// @ts-check
// The host of the page `ortho site` writes: what the VS Code preview's script,
// preview.js, asks of VS Code, the page does itself. It hands that script the model
// written into the page, opens a line of the model where the site says the model's
// files are, in the same tab, and keeps the view shown in the page's address, a step
// in the browser's history for each, so a link can name a view and Back returns to the
// view before. It runs after levels.js and before preview.js.
(function () {
  /**
   * The model, as ortho site wrote it into the page.
   * @type {{ folder: string, source: string, views: { file: string, svg: string, markdown: string }[], requirements: any }}
   */
  const model = JSON.parse(document.getElementById('model')?.textContent ?? '{}');
  // @ts-ignore levels.js, loaded before this script, sets it
  const levels = window.orthoLevels;
  /** Where the model's files are, such as https://github.com/owner/repo/blob/<commit>. */
  const source = model.source.replace(/\/+$/, '');
  const key = `ortho:${location.pathname}`;

  /** What preview.js keeps between visits: the tab chosen, where each stands, the zooms. */
  let state = {};
  try {
    state = JSON.parse(sessionStorage.getItem(key) || '{}');
  } catch {}

  /** The view a link to the page names, as #physical-view-drone.svg, if it has one. */
  function asked() {
    try {
      return decodeURIComponent(location.hash.slice(1));
    } catch {
      return '';
    }
  }

  /**
   * Turns the tab of the view in `file` to it, the levels above it on its path.
   * @param {string} file
   */
  function standAt(file) {
    const group = levels.groups(model.views).find((/** @type {any} */ g) => g.views.some((/** @type {any} */ v) => v.file === file));
    if (!group) return false;
    const view = group.views.find((/** @type {any} */ v) => v.file === file);
    state.tab = group.key;
    state.paths = { ...state.paths, [group.key]: levels.pathTo(group, view) };
    return true;
  }

  /** The view on screen, as preview.js last said. */
  let showing = '';

  /**
   * Where a file of the model is, at a line, from the folder ortho site ran in.
   * @param {string} file @param {string | number} [line]
   */
  function addressOf(file, line) {
    const path = file.replace(/^\.\//, '').split('/').map(encodeURIComponent).join('/');
    return `${source}/${path}${line ? `#L${line}` : ''}`;
  }

  /** In the same tab: Back returns to the view the line was opened from. @param {string} address */
  function open(address) {
    location.assign(address);
  }

  /** @param {any} message */
  function postMessage(message) {
    if (message.type === 'showing') {
      const first = !showing;
      showing = message.file;
      // The address names the view shown, so it can be shared. Each view turned to is a
      // step back, but the first, shown on opening the page, takes the page's place.
      if (asked() !== showing) {
        const address = `#${encodeURIComponent(showing)}`;
        if (first) history.replaceState(null, '', address);
        else history.pushState(null, '', address);
      }
    } else if (message.type === 'open' && source) {
      open(addressOf(message.file, message.line));
    } else if (message.type === 'openLink' && source) {
      const href = String(message.href);
      if (/^https?:/.test(href)) {
        open(href);
      } else {
        // A table of requirements links to the model from the folder ortho site ran in.
        const place = /^([^#]*)(?:#L(\d+))?$/.exec(href);
        if (place) open(addressOf(decodeURIComponent(place[1]), place[2]));
      }
    }
  }

  // @ts-ignore preview.js reads it in place of VS Code's
  window.orthoHost = {
    opens: Boolean(source),
    getState: () => state,
    /** @param {any} next */
    setState(next) {
      state = next;
      try {
        sessionStorage.setItem(key, JSON.stringify(state));
      } catch {}
    },
    postMessage,
  };
  if (!source) document.body.classList.add('opens-nothing');
  if (asked()) standAt(asked());

  /** Hands preview.js the model, as VS Code hands it each render. */
  function show() {
    const rendered = { type: 'rendered', folder: model.folder, errors: [], notes: [], ...model };
    window.dispatchEvent(new MessageEvent('message', { data: rendered }));
  }
  // preview.js listens once it has run, after this script.
  document.addEventListener('DOMContentLoaded', show);
  // Back, Forward or a link to another view of the page, followed or typed, turns to it.
  function follow() {
    if (asked() !== showing && standAt(asked())) show();
  }
  window.addEventListener('popstate', follow);
  window.addEventListener('hashchange', follow);
})();
