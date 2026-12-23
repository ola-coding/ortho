// @ts-check
// The preview panel's page: a tab for each kind of view ortho drew, the chosen view's
// diagram or table of requirements, and what ortho reported. A tab shows one level of
// its kind at a time: the top first, the levels below opened from the boxes that link
// to them, and the way back up above the diagram. The extension sends each render as a
// message. The page `ortho site` writes runs this script too, with a host of its own in
// place of VS Code's.
(function () {
  /**
   * What the page asks of whoever shows it: VS Code, or the page ortho site writes.
   * `opens` is false where a click opens no line.
   * @type {{ postMessage: (message: any) => void, getState: () => any, setState: (state: any) => void, opens?: boolean }}
   */
  // @ts-ignore acquireVsCodeApi is given to webviews by VS Code; orthoHost by the site's page
  const host = window.orthoHost ?? acquireVsCodeApi();
  /**
   * A tooltip naming the file and line a click opens, or that a box comes from.
   * @param {string} file @param {string | number} [line]
   */
  function opening(file, line) {
    const where = line === undefined ? file : `${file} line ${line}`;
    return host.opens === false ? where : `Open ${where}`;
  }
  const tabs = /** @type {HTMLElement} */ (document.getElementById('tabs'));
  const messages = /** @type {HTMLElement} */ (document.getElementById('messages'));
  const diagram = /** @type {HTMLElement} */ (document.getElementById('diagram'));
  const actions = /** @type {HTMLElement} */ (document.getElementById('actions'));
  // What scrolls: all below the header, which stays put.
  const page = /** @type {HTMLElement} */ (document.getElementById('page'));
  const picker = /** @type {HTMLSelectElement} */ (document.getElementById('zoom'));
  // The page ortho site writes has no save buttons.
  const saveOne = /** @type {HTMLButtonElement | null} */ (document.getElementById('save-one'));
  const saveAll = /** @type {HTMLButtonElement | null} */ (document.getElementById('save-all'));
  saveOne?.addEventListener('click', () => host.postMessage({ type: 'save' }));
  saveAll?.addEventListener('click', () => host.postMessage({ type: 'saveAll' }));

  /** @type {'none' | 'current' | 'stale'} */
  let shown = 'none';

  /**
   * The zoom picker and the save buttons: hidden with no views, the picker hidden for
   * the table of requirements, and the buttons disabled while the model does not load,
   * since the views shown then no longer match it. The first saves the view shown: a
   * diagram as SVG, or the table of requirements as Markdown.
   * @param {'none' | 'current' | 'stale'} [state]
   */
  function showActions(state = shown) {
    shown = state;
    actions.hidden = state === 'none';
    const markdown = Boolean(selectedView()?.markdown);
    picker.hidden = markdown;
    if (!saveOne || !saveAll) return;
    const why = state === 'stale' ? 'The model does not load now: fix its problems to save its views' : '';
    saveOne.textContent = markdown ? 'Save Markdown…' : 'Save SVG…';
    saveOne.disabled = saveAll.disabled = state === 'stale';
    saveOne.title = why || (markdown ? 'Save the table shown as a Markdown file' : 'Save the view shown as an SVG file');
    saveAll.title = why || 'Save every view into a folder';
  }

  // @ts-ignore levels.js, loaded before this script, sets it
  const levels = window.orthoLevels;
  /** How long a first click on a box with a level below waits for a second, in ms. */
  const DOUBLE_CLICK = 250;

  // @ts-ignore zoom.js, loaded before this script, sets it
  const zoom = window.orthoZoom;

  /**
   * The tab chosen, where each tab stands, as the files from its top down, and the zoom
   * of each view zoomed, by its file.
   * @type {{ folder?: string, tab?: string, paths?: Record<string, string[]>, zoom?: Record<string, 'fit' | number> }}
   */
  const state = host.getState() || {};
  /**
   * The diagram on screen: its SVG, the file of its view, and the size it is written at.
   * @type {{ svg: SVGSVGElement, file: string, size: { width: number, height: number } } | undefined}
   */
  let drawn;
  /**
   * The scale each view was last drawn at, by its file. A render draws a view at it
   * before fitting it, so the page keeps its length, and where it is scrolled to, while
   * the model is edited.
   * @type {Record<string, number>}
   */
  const drawnAt = {};
  /** @type {{ file: string, title: string, heading: string, summary: string, svg: string, markdown: string }[]} */
  let views = [];
  /**
   * Where each requirement is declared, by its ID, or by its name for one without.
   * @type {{ byId: Record<string, { file: string, line: number }>, byName: Record<string, { file: string, line: number }> }}
   */
  let requirements = { byId: {}, byName: {} };

  /** The views in tabs, one for each kind. */
  function tabGroups() {
    return levels.groups(views);
  }

  /** The tab chosen, or else the first. */
  function selectedGroup() {
    const groups = tabGroups();
    return groups.find((group) => group.key === state.tab) || groups[0];
  }

  /**
   * Where a tab stands: the files from its top down to the view it shows.
   * @param {{ key: string, views: { file: string }[] }} group
   * @returns {string[]}
   */
  function pathOf(group) {
    return levels.place(group, state.paths?.[group.key]);
  }

  /** The view on screen: the one the chosen tab stands at. */
  function selectedView() {
    const group = selectedGroup();
    if (!group) return undefined;
    const file = pathOf(group).at(-1);
    return views.find((v) => v.file === file);
  }

  function save() {
    host.setState(state);
  }

  /** @param {string} tag @param {Record<string, string>} [attributes] @param {string} [text] */
  function element(tag, attributes = {}, text = '') {
    const node = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
    node.textContent = text;
    return node;
  }

  /** @param {string} text @param {string} kind */
  function message(text, kind) {
    const node = element('p', { class: `message ${kind}` }, text);
    messages.append(node);
    return node;
  }

  function showSelected() {
    const group = selectedGroup();
    const view = selectedView();
    for (const button of tabs.querySelectorAll('button')) {
      button.setAttribute('aria-selected', String(button.getAttribute('data-key') === group?.key));
    }
    diagram.replaceChildren();
    drawn = undefined;
    showActions();
    if (!group || !view) return;
    // The extension saves the view on screen.
    host.postMessage({ type: 'showing', file: view.file });
    const where = pathBar(group);
    if (where) diagram.append(where);
    if (view.markdown) {
      diagram.append(tableOfRequirements(view));
      return;
    }
    const parsed = new DOMParser().parseFromString(view.svg, 'image/svg+xml').documentElement;
    if (parsed.nodeName !== 'svg') {
      diagram.append(element('p', { class: 'empty' }, `${view.heading} could not be read.`));
      return;
    }
    const svg = /** @type {SVGSVGElement} */ (document.importNode(parsed, true));
    svg.setAttribute('role', 'img');
    svg.setAttribute('aria-label', view.heading);
    drawn = { svg, file: view.file, size: writtenSize(svg) };
    drawAt(drawnAt[view.file] ?? 1);
    for (const box of svg.querySelectorAll('[data-line]')) {
      const file = box.getAttribute('data-file') || '';
      const tip = document.createElementNS('http://www.w3.org/2000/svg', 'title');
      tip.textContent = opening(file.split('/').pop() ?? '', box.getAttribute('data-line') ?? '');
      // A box with a view of its own one level down carries a mark, a link to it in
      // the SVG, which here is no more than a sign: the box opens it on a double-click.
      const link = box.querySelector('a[href]');
      if (link) {
        link.querySelector('title')?.remove();
        const below = views.find((v) => v.file === link.getAttribute('href'));
        if (below) tip.textContent += ` · double-click to open ${levels.nameSeenFrom(nameOf(view), nameOf(below))}`;
      }
      box.prepend(tip);
    }
    /** The line a box with a level below opens, held until a second click could come. */
    let pending = 0;
    svg.addEventListener('click', (event) => {
      // A box opens the line that declares it; anywhere else switches between Fit and
      // actual size.
      const box = /** @type {Element} */ (event.target).closest('[data-line]');
      if (box) {
        // VS Code would open the mark's link itself, as a file.
        event.preventDefault();
        event.stopPropagation();
        const open = () =>
          host.postMessage({ type: 'open', file: box.getAttribute('data-file'), line: box.getAttribute('data-line') });
        clearTimeout(pending);
        // A box with a level below waits, so a double-click does not open the line too.
        if (box.querySelector('a[href]')) pending = setTimeout(open, DOUBLE_CLICK);
        else open();
        return;
      }
      zoomTo(zoom.toggled(zoomOf(view.file)), { x: event.clientX, y: event.clientY });
    });
    svg.addEventListener('dblclick', (event) => {
      // A box with a view of its own opens it, one level down, in this tab.
      const link = /** @type {Element} */ (event.target).closest('[data-line]')?.querySelector('a[href]');
      if (!link) return;
      clearTimeout(pending);
      showView(link.getAttribute('href') || '');
    });
    // A double-click on a box selects no text.
    svg.addEventListener('mousedown', (event) => {
      if (event.detail > 1 && /** @type {Element} */ (event.target).closest('[data-line]')) event.preventDefault();
    });
    diagram.append(svg, element('p', { class: 'summary' }, view.summary));
    showZoom();
  }

  /**
   * The size an SVG is written at, its actual size.
   * @param {SVGSVGElement} svg
   */
  function writtenSize(svg) {
    const box = svg.viewBox.baseVal;
    return {
      width: parseFloat(svg.getAttribute('width') ?? '') || box?.width || 0,
      height: parseFloat(svg.getAttribute('height') ?? '') || box?.height || 0,
    };
  }

  /**
   * A view's zoom: Fit unless it was zoomed.
   * @param {string} file
   * @returns {'fit' | number}
   */
  function zoomOf(file) {
    return state.zoom?.[file] ?? 'fit';
  }

  /**
   * Draws the diagram on screen at `scale`, its SVG redrawn at that size, sharp.
   * @param {number} scale
   */
  function drawAt(scale) {
    if (!drawn || !(drawn.size.width > 0 && drawn.size.height > 0)) return;
    drawn.svg.style.width = `${drawn.size.width * scale}px`;
    drawn.svg.style.height = `${drawn.size.height * scale}px`;
    drawnAt[drawn.file] = scale;
  }

  /**
   * The room Fit fills: the panel's width, and its height under the header, less what
   * the view shows besides its diagram (the way back up, the summary, the padding), and
   * a pixel or two, so that no scroll bar comes and goes. What ortho reported, above
   * the view, is left out, so that a diagram does not shrink and grow as the model is
   * typed and its problems come and go.
   */
  function room() {
    if (!drawn) return { width: 0, height: 0 };
    const style = getComputedStyle(diagram);
    const rest = diagram.getBoundingClientRect().height - drawn.svg.getBoundingClientRect().height;
    return {
      width: diagram.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - 2,
      height: page.clientHeight - rest - 2,
    };
  }

  /**
   * The scale a zoom draws the diagram on screen at.
   * @param {'fit' | number} at
   * @returns {number}
   */
  function scaleOf(at) {
    if (at !== 'fit') return at;
    return drawn ? zoom.fit(drawn.size, room()) : 1;
  }

  /**
   * Draws the diagram on screen at its view's zoom, and shows the zoom in the picker.
   * With `point`, the point of the diagram under it, in the window, stays under it.
   * @param {{ x: number, y: number }} [point]
   */
  function showZoom(point) {
    if (!drawn) return;
    const at = zoomOf(drawn.file);
    const before = drawn.svg.getBoundingClientRect();
    const scale = scaleOf(at);
    drawAt(scale);
    if (point) {
      const by = zoom.keep(point, before, drawn.svg.getBoundingClientRect());
      page.scrollBy(by.x, by.y);
    }
    // A click on the background zooms in or out, to Fit or to actual size.
    diagram.classList.toggle('zooms-out', scaleOf(zoom.toggled(at)) < scale);
    picker.replaceChildren(
      ...zoom.choices(at).map((/** @type {{ value: string, label: string, selected: boolean }} */ choice) => {
        const option = /** @type {HTMLOptionElement} */ (element('option', { value: choice.value }, choice.label));
        option.selected = choice.selected;
        return option;
      }),
    );
    const now = at === 'fit' ? `Fit, the whole diagram, at ${zoom.label(scale)}` : `${zoom.label(scale)}, 100% being actual size`;
    picker.title = `Zoom: ${now}. Ctrl+wheel or a pinch zooms around the pointer.`;
  }

  /**
   * Zooms the diagram on screen to `to`, keeping the point at `point` in the window, or
   * else the middle of what shows under the header, where it is; Fit shows the page
   * from the top.
   * @param {'fit' | number} to
   * @param {{ x: number, y: number }} [point]
   */
  function zoomTo(to, point) {
    if (!drawn) return;
    state.zoom = { ...state.zoom, [drawn.file]: to };
    save();
    if (to === 'fit') {
      showZoom();
      page.scrollTo(0, 0);
    } else {
      const shows = page.getBoundingClientRect();
      showZoom(point ?? { x: shows.left + page.clientWidth / 2, y: shows.top + page.clientHeight / 2 });
    }
  }

  picker.addEventListener('change', () => zoomTo(picker.value === 'fit' ? 'fit' : Number(picker.value)));

  // Ctrl+wheel zooms the diagram around the pointer; a pinch on a touchpad arrives as
  // Ctrl+wheel too. The page itself never zooms.
  window.addEventListener(
    'wheel',
    (event) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      if (!drawn || !diagram.contains(/** @type {Node} */ (event.target))) return;
      const scale = drawnAt[drawn.file] ?? 1;
      zoomTo(zoom.wheel(scale, event.deltaY, event.deltaMode), { x: event.clientX, y: event.clientY });
    },
    { passive: false },
  );

  // Fit fits the panel as it is resized.
  window.addEventListener('resize', () => {
    if (drawn && zoomOf(drawn.file) === 'fit') showZoom();
  });

  /**
   * Puts a tab at `path`, the files from its top down, and shows it.
   * @param {{ key: string }} group
   * @param {string[]} path
   */
  function stand(group, path) {
    state.tab = group.key;
    state.paths = { ...state.paths, [group.key]: path };
    save();
    showTabs();
    showSelected();
  }

  /**
   * Opens the view rendered to `file`, one level down from the view on screen, in the
   * tab of its kind.
   * @param {string} file
   */
  function showView(file) {
    const group = tabGroups().find((g) => g.views.some((v) => v.file === file));
    if (!group) return;
    const from = group === selectedGroup() ? pathOf(group) : [];
    stand(group, levels.down(group, from, file));
  }

  /**
   * A view's name as its model declares it, or else as its file reads.
   * @param {{ heading: string, svg: string, markdown: string, file: string }} view
   */
  function nameOf(view) {
    return levels.viewName(view) || view.heading;
  }

  /**
   * Where the tab stands, above its diagram: the views from its top down to the one
   * shown, each but the last a button back up to it, and, standing at the top of a
   * tab with several, a choice of them. Below the top, the top is a button too, since
   * choosing the view already chosen would do nothing. Nothing for a tab of one view.
   * @param {{ key: string, views: { file: string, heading: string, svg: string, markdown: string }[] }} group
   */
  function pathBar(group) {
    if (group.views.length < 2) return undefined;
    const path = pathOf(group);
    const steps = path.map((file) => /** @type {any} */ (group.views.find((v) => v.file === file)));
    const nav = element('nav', { class: 'path', 'aria-label': 'Where you are' });
    const choosing = levels.tops(group).length > 1 && path.length === 1;
    if (choosing) {
      const choice = /** @type {HTMLSelectElement} */ (element('select', { title: 'The views at the top' }));
      for (const top of levels.tops(group)) {
        const option = /** @type {HTMLOptionElement} */ (element('option', { value: top.file }, nameOf(top)));
        option.selected = top.file === path[0];
        choice.append(option);
      }
      choice.addEventListener('change', () => stand(group, [choice.value]));
      nav.append(choice);
    }
    steps.forEach((step, i) => {
      if (choosing) return;
      const name = i === 0 ? nameOf(step) : levels.nameSeenFrom(nameOf(steps[i - 1]), nameOf(step));
      if (nav.childElementCount > 0) nav.append(element('span', { class: 'step', 'aria-hidden': 'true' }, '›'));
      if (i === steps.length - 1) {
        nav.append(element('span', { class: 'here', 'aria-current': 'page', title: nameOf(step) }, name));
      } else {
        const button = element('button', { type: 'button', title: `Back up to ${nameOf(step)}` }, name);
        button.addEventListener('click', () => stand(group, path.slice(0, i + 1)));
        nav.append(button);
      }
    });
    return nav;
  }

  /**
   * A table of requirements as GitHub shows its Markdown: a box under each
   * requirement's heading, which opens the line that declares it, and links that open
   * the model's lines or move to a requirement in the table.
   * @param {{ heading: string, markdown: string }} view
   */
  function tableOfRequirements(view) {
    // @ts-ignore markdown.js, loaded before this script, sets it
    const reader = window.orthoMarkdown;
    const blocks = reader.parse(view.markdown);
    const page = element('article', { class: 'doc', 'aria-label': view.heading });
    for (let i = 0; i < blocks.length; i++) {
      const block = blocks[i];
      const next = blocks[i + 1];
      if (block.type === 'heading' && next?.type === 'table' && reader.plainText(next.head[1] ?? []) === 'Statement') {
        // The formal part, a table right under the box, is the lower half of the box.
        const after = blocks[i + 2];
        const formal = after?.type === 'table' && reader.plainText(after.head[0] ?? []) !== 'ID' ? after : undefined;
        page.append(requirementBox(reader, block, next, formal));
        i += formal ? 2 : 1;
      } else {
        page.append(blockNode(block));
      }
    }
    return page;
  }

  /**
   * A requirement's heading and box, with its formal part when it has one, which open
   * the line that declares it, found by its ID or, without one, by its name.
   * @param {any} reader
   * @param {any} heading
   * @param {any} table
   * @param {any} [formal]
   */
  function requirementBox(reader, heading, table, formal) {
    const box = element('section', { class: 'requirement' });
    box.append(blockNode(heading), blockNode(table));
    if (formal) box.append(blockNode(formal));
    const id = reader.plainText(table.rows[0]?.[0] ?? []);
    const at = requirements.byId[id] ?? requirements.byName[reader.plainText(heading.children)];
    if (!at) return box;
    box.classList.add('opens');
    box.title = opening(at.file.split('/').pop() ?? '', at.line);
    box.addEventListener('click', (event) => {
      // Text selected to copy it, or a link, is not a click on the box.
      if (String(window.getSelection() ?? '') || /** @type {Element} */ (event.target).closest('a')) return;
      host.postMessage({ type: 'open', file: at.file, line: String(at.line) });
    });
    return box;
  }

  /** @param {any} block */
  function blockNode(block) {
    if (block.type === 'heading') {
      const node = element(`h${block.level}`, { 'data-anchor': block.id });
      node.append(...inlineNodes(block.children));
      return node;
    }
    if (block.type === 'paragraph') {
      const node = element('p');
      node.append(...inlineNodes(block.children));
      return node;
    }
    const table = element('table');
    const head = element('tr');
    for (const cell of block.head) {
      const th = element('th');
      th.append(...inlineNodes(cell));
      head.append(th);
    }
    const body = element('tbody');
    for (const row of block.rows) {
      const tr = element('tr');
      for (const cell of row) {
        const td = element('td');
        td.append(...inlineNodes(cell));
        tr.append(td);
      }
      body.append(tr);
    }
    const thead = element('thead');
    thead.append(head);
    table.append(thead, body);
    return table;
  }

  /**
   * @param {any[]} children
   * @returns {Node[]}
   */
  function inlineNodes(children) {
    return children.map((child) => {
      if (child.type === 'text') return document.createTextNode(child.text);
      if (child.type === 'br') return element('br');
      if (child.type === 'code') {
        const code = element('code');
        code.textContent = child.text;
        return code;
      }
      if (child.type === 'sub') {
        const sub = element('sub');
        sub.append(...inlineNodes(child.children));
        return sub;
      }
      const link = element('a', { href: '#' });
      link.append(...inlineNodes(child.children));
      const href = String(child.href);
      if (href.startsWith('#')) {
        link.title = `Go to ${link.textContent}`;
        link.addEventListener('click', (event) => {
          event.preventDefault();
          const target = diagram.querySelector(`[data-anchor="${CSS.escape(href.slice(1))}"]`);
          if (!target) return;
          target.scrollIntoView({ behavior: 'smooth', block: 'start' });
          const box = target.closest('.requirement') ?? target;
          box.animate([{ background: 'var(--vscode-editor-findMatchHighlightBackground)' }, { background: 'transparent' }], 1200);
        });
      } else {
        const place = /^([^#]*)(?:#L(\d+))?$/.exec(href);
        const file = decodeURIComponent(place?.[1] ?? href).split('/').pop();
        link.title = opening(file ?? '', place?.[2]);
        link.addEventListener('click', (event) => {
          event.preventDefault();
          host.postMessage({ type: 'openLink', href });
        });
      }
      return link;
    });
  }

  function showTabs() {
    tabs.replaceChildren(
      ...tabGroups().map((group) => {
        // A view from an ortho that names no kind keeps a tab of its own, as before.
        const label = group.label ?? /** @type {any} */ (group.views[0]).title;
        const shown = views.find((v) => v.file === pathOf(group).at(-1));
        const button = element('button', { role: 'tab', type: 'button', 'data-key': group.key }, label);
        if (shown) button.title = nameOf(shown);
        button.addEventListener('click', () => {
          state.tab = group.key;
          save();
          showSelected();
        });
        return button;
      }),
    );
  }

  window.addEventListener('message', (event) => {
    const data = event.data;
    if (data.type === 'missing') {
      showActions('none');
      messages.replaceChildren();
      const node = message(
        `ortho was not found ("${data.ortho}"). Install it, or set ortho.path to where it is.`,
        'error',
      );
      const install = element('button', { type: 'button' }, 'How to install');
      install.addEventListener('click', () => host.postMessage({ type: 'install' }));
      const settings = element('button', { type: 'button' }, 'Set ortho.path');
      settings.addEventListener('click', () => host.postMessage({ type: 'settings' }));
      node.append(element('br'), install, settings);
    } else if (data.type === 'rendered') {
      // Another model's diagrams never stand in for this one's.
      if (state.folder !== data.folder) views = [];
      state.folder = data.folder;
      save();
      messages.replaceChildren();
      for (const error of data.errors) message(error, 'error');
      for (const note of data.notes) message(note, data.failed ? 'error' : 'info');
      if (data.views.length > 0) {
        views = data.views;
        requirements = data.requirements ?? { byId: {}, byName: {} };
        showTabs();
        showSelected();
        diagram.classList.remove('stale');
        showActions('current');
      } else if (views.length > 0) {
        // The model does not load now: the last diagrams stay, faded, until it does.
        diagram.classList.add('stale');
        showActions('stale');
      } else {
        diagram.replaceChildren(element('p', { class: 'empty' }, 'No diagrams yet.'));
        showActions('none');
      }
    }
  });
})();
