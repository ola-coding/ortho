// @ts-check
// The live preview: a panel beside a SysML v2 model showing every view ortho draws from
// it, and its table of requirements, rendered again as the model is typed, with ortho's
// problems in the Problems panel; and `ortho lsp` for going to what a name names.
'use strict';

const vscode = require('vscode');
const crypto = require('node:crypto');
const path = require('node:path');
const {
  readReport,
  viewTitle,
  tabTitles,
  runOrtho,
  keepOnly,
  bundledOrtho,
  chooseOrtho,
  orthoFolder,
  makeExecutable,
  markedSource,
  mirrorModel,
  requirementLines,
  relinkMarkdown,
} = require('./ortho');
const fs = require('node:fs');
const { instructionFiles, targetFolders } = require('./instructions');
const { EXAMPLES, freeName, firstFile } = require('./examples');
const { Server } = require('./server');

const INSTALL_URL = 'https://github.com/ola-coding/ortho#install';
/** The file of an example just copied into a folder another window opens, to open there. */
const OPEN_ON_START = 'ortho.openOnStart';
/** Where each model's diagrams were last saved, by the model's folder. */
const SAVE_FOLDERS = 'ortho.saveFolders';
/** How long typing pauses before the model is rendered again, in milliseconds. */
const TYPING_PAUSE = 500;

/** The language server, started with the ortho the preview runs. */
const server = new Server();

/** @param {vscode.ExtensionContext} context */
function activate(context) {
  makeExecutable(bundledOrtho(context.extensionPath));
  putOnTerminalPath(context);
  server.start(orthoOf(context));
  const problems = vscode.languages.createDiagnosticCollection('ortho');
  const preview = new Preview(context, problems);
  context.subscriptions.push(
    problems,
    preview,
    vscode.commands.registerCommand('ortho.openPreview', (/** @type {vscode.Uri | undefined} */ uri) =>
      preview.open(uri),
    ),
    vscode.commands.registerCommand('ortho.renderAgain', () => preview.render()),
    vscode.commands.registerCommand('ortho.saveDiagram', () => preview.saveShown()),
    vscode.commands.registerCommand('ortho.saveDiagrams', () => preview.saveAll()),
    vscode.commands.registerCommand('ortho.addAiInstructions', () => addAiInstructions(context, preview)),
    vscode.commands.registerCommand('ortho.openExample', () => openExample(context)),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration('ortho.path')) return;
      putOnTerminalPath(context);
      server.start(orthoOf(context));
    }),
    // In a folder VS Code does not trust, its own `ortho.path` is ignored, as
    // package.json asks; once trusted, the ortho it names takes over.
    vscode.workspace.onDidGrantWorkspaceTrust(() => {
      putOnTerminalPath(context);
      server.start(orthoOf(context));
      preview.render();
    }),
    // A preview open when VS Code closed opens again on the same model.
    vscode.window.registerWebviewPanelSerializer(Preview.viewType, {
      async deserializeWebviewPanel(panel, /** @type {{ folder?: unknown } | undefined} */ state) {
        preview.adopt(panel, typeof state?.folder === 'string' ? state.folder : undefined);
      },
    }),
  );
  openCopiedExample(context);
}

function deactivate() {
  return server.stop();
}

/**
 * The ortho the preview runs: the one `ortho.path` names, else the one the extension
 * carries. VS Code leaves out a folder's own `ortho.path` while the folder is not trusted.
 * @param {vscode.ExtensionContext} context
 */
function orthoOf(context) {
  return chooseOrtho(
    vscode.workspace.getConfiguration('ortho').get('path', ''),
    bundledOrtho(context.extensionPath),
  );
}

/**
 * Puts the ortho the preview runs first on the PATH of VS Code's terminals, where
 * agents run their commands, so that they check their work with the same ortho.
 * @param {vscode.ExtensionContext} context
 */
function putOnTerminalPath(context) {
  const terminals = context.environmentVariableCollection;
  terminals.clear();
  const folder = orthoFolder(orthoOf(context));
  if (!folder) return;
  terminals.description = 'Puts the ortho that the Ortho extension runs on the PATH.';
  terminals.prepend('PATH', folder + path.delimiter);
}

/**
 * Copies an example the extension carries into a folder the user picks, then opens its
 * use case view with the preview beside it. A copy outside the open workspace opens as
 * a folder of its own, where the extension, starting there, opens the file.
 * @param {vscode.ExtensionContext} context
 */
async function openExample(context) {
  const picked = await vscode.window.showQuickPick(
    EXAMPLES.map((example) => ({ label: example.label, detail: example.detail, example })),
    { placeHolder: 'Which example should be copied and opened?' },
  );
  if (!picked) return;
  const { example } = picked;
  const parents = await vscode.window.showOpenDialog({
    canSelectFiles: false,
    canSelectFolders: true,
    canSelectMany: false,
    openLabel: 'Copy Here',
    title: `Where should the ${example.label.toLowerCase()} example go?`,
    defaultUri: vscode.workspace.workspaceFolders?.[0]?.uri,
  });
  if (!parents?.[0]) return;
  const parent = parents[0];
  const taken = new Set((await vscode.workspace.fs.readDirectory(parent)).map(([name]) => name));
  const target = vscode.Uri.joinPath(parent, freeName(example.name, (name) => taken.has(name)));
  const source = vscode.Uri.joinPath(context.extensionUri, 'examples', example.name);
  const files = (await vscode.workspace.fs.readDirectory(source)).map(([name]) => name);
  await vscode.workspace.fs.createDirectory(target);
  for (const file of files) {
    await vscode.workspace.fs.copy(vscode.Uri.joinPath(source, file), vscode.Uri.joinPath(target, file));
  }
  const first = vscode.Uri.joinPath(target, firstFile(files));
  if (vscode.workspace.getWorkspaceFolder(first)) {
    await showWithPreview(first);
    return;
  }
  await context.globalState.update(OPEN_ON_START, first.toString());
  const open = vscode.workspace.workspaceFolders?.length ? { forceNewWindow: true } : {};
  await vscode.commands.executeCommand('vscode.openFolder', target, open);
}

/**
 * Opens the example the last Open example copied, once the window that opens its
 * folder starts. Any other window leaves it to that one.
 * @param {vscode.ExtensionContext} context
 */
async function openCopiedExample(context) {
  const copied = context.globalState.get(OPEN_ON_START);
  if (typeof copied !== 'string') return;
  const first = vscode.Uri.parse(copied);
  if (!vscode.workspace.getWorkspaceFolder(first)) return;
  await context.globalState.update(OPEN_ON_START, undefined);
  await showWithPreview(first);
}

/** @param {vscode.Uri} uri */
async function showWithPreview(uri) {
  await vscode.window.showTextDocument(uri);
  await vscode.commands.executeCommand('ortho.openPreview', uri);
}

/**
 * Writes the AI instructions into a folder the user picks: a skill for Claude Code,
 * instructions for Copilot, and an AGENTS.md for other agents, from the files the
 * extension carries in ai/. Files that are already there are replaced only once the
 * user says so; AGENTS.md is never replaced, nor written beside another agent file.
 * @param {vscode.ExtensionContext} context
 * @param {Preview} preview
 */
async function addAiInstructions(context, preview) {
  const folder = await pickInstructionsFolder(preview);
  if (!folder) return;
  const ai = /** @type {import('./instructions').Sources} */ ({});
  for (const name of ['LANGUAGE', 'VIEWS', 'WORKFLOW', 'MISTAKES', 'AGENTS']) {
    const bytes = await vscode.workspace.fs.readFile(vscode.Uri.joinPath(context.extensionUri, 'ai', `${name}.md`));
    ai[/** @type {keyof typeof ai} */ (name)] = new TextDecoder().decode(bytes);
  }
  const files = [];
  /** @type {{ path: string, content: string, there: string } | undefined} */
  let kept;
  for (const file of instructionFiles(ai)) {
    if (!file.unlessAny) {
      files.push(file);
      continue;
    }
    let there;
    for (const name of file.unlessAny) {
      if (await exists(vscode.Uri.joinPath(folder.uri, name))) {
        there = name;
        break;
      }
    }
    if (there) kept = { ...file, there };
    else files.push(file);
  }
  const existing = [];
  for (const file of files) {
    const uri = vscode.Uri.joinPath(folder.uri, file.path);
    if (await exists(uri)) existing.push(file.path);
  }
  if (existing.length > 0) {
    const replace = 'Replace';
    const answer = await vscode.window.showWarningMessage(
      `Replace the AI instructions already in ${folder.name}?`,
      { modal: true, detail: existing.join('\n') },
      replace,
    );
    if (answer !== replace) return;
  }
  for (const file of files) {
    const uri = vscode.Uri.joinPath(folder.uri, file.path);
    await vscode.workspace.fs.createDirectory(vscode.Uri.joinPath(uri, '..'));
    await vscode.workspace.fs.writeFile(uri, new TextEncoder().encode(file.content));
  }
  if (kept) {
    const copy = 'Copy the lines';
    const answer = await vscode.window.showInformationMessage(
      `Added AI instructions for Claude Code and Copilot to ${folder.name}. ${kept.there} is already there, so AGENTS.md was not written: add its lines to ${kept.there} for other agents.`,
      copy,
    );
    if (answer === copy) await vscode.env.clipboard.writeText(kept.content);
    return;
  }
  const open = 'Open the skill';
  const answer = await vscode.window.showInformationMessage(
    `Added AI instructions for Claude Code, Copilot and other agents to ${folder.name}.`,
    open,
  );
  if (answer === open) {
    await vscode.window.showTextDocument(vscode.Uri.joinPath(folder.uri, files[0].path));
  }
}

/**
 * Asks where the AI instructions should go, always, naming each folder: the folders
 * open in the window, then the folder of the model being worked on, the active .sysml
 * file's or else the preview's, then any other folder.
 * @param {Preview} preview
 * @returns {Promise<{ uri: vscode.Uri, name: string } | undefined>}
 */
async function pickInstructionsFolder(preview) {
  const title = 'Where should the AI instructions go?';
  const document = vscode.window.activeTextEditor?.document;
  const modelFolder =
    document?.languageId === 'sysml' && document.uri.scheme === 'file' ? modelOf(document.uri) : preview.folder;
  const model = modelFolder
    ? { name: path.basename(modelFolder), fsPath: modelFolder, uri: vscode.Uri.file(modelFolder), open: false }
    : undefined;
  const open = (vscode.workspace.workspaceFolders ?? []).map((folder) => ({
    name: folder.name,
    fsPath: folder.uri.fsPath,
    uri: folder.uri,
    open: true,
  }));
  /** @type {(vscode.QuickPickItem & { folder?: { uri: vscode.Uri, name: string } })[]} */
  const items = targetFolders(open, model).map((folder) => ({
    label: `$(${folder.open ? 'root-folder' : 'folder'}) ${folder.name}`,
    description: folder.description,
    detail: folder.detail,
    folder,
  }));
  items.push({ label: '$(folder-opened) Choose another folder…' });
  const picked = await vscode.window.showQuickPick(items, { placeHolder: title });
  if (!picked) return undefined;
  if (picked.folder) return picked.folder;
  const chosen = await vscode.window.showOpenDialog({
    canSelectFiles: false,
    canSelectFolders: true,
    canSelectMany: false,
    openLabel: 'Add Here',
    title,
    defaultUri: items[0].folder?.uri,
  });
  return chosen?.[0] && { uri: chosen[0], name: path.basename(chosen[0].fsPath) };
}

/** @param {vscode.Uri} uri */
async function exists(uri) {
  try {
    await vscode.workspace.fs.stat(uri);
    return true;
  } catch {
    return false;
  }
}

/** A view ortho wrote, as text: a diagram to show inline, where a click on a box can be heard, or a table of requirements. */
function readText(/** @type {string} */ file) {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return '';
  }
}

/** The model a file belongs to: every .sysml file in its folder, read as one model. */
function modelOf(/** @type {vscode.Uri} */ uri) {
  return path.dirname(uri.fsPath);
}

class Preview {
  static viewType = 'ortho.preview';

  /**
   * @param {vscode.ExtensionContext} context
   * @param {vscode.DiagnosticCollection} problems
   */
  constructor(context, problems) {
    this.context = context;
    this.problems = problems;
    /** @type {vscode.WebviewPanel | undefined} */
    this.panel = undefined;
    /** The folder whose model is shown. */
    /** @type {string | undefined} */
    this.folder = undefined;
    /** Where ortho ran for the model shown, which the boxes name their files from. */
    /** @type {string | undefined} */
    this.cwd = undefined;
    this.rendering = false;
    this.again = false;
    /** @type {Map<string, string>} each model's render whose diagrams are on screen */
    this.shown = new Map();
    /** @type {vscode.Uri[]} the files that have problems now, to clear on the next render */
    this.reported = [];
    /**
     * The views on screen, to save: the model's folder, the render they are from, the
     * copy of the model it rendered, their files, and whether the model still renders
     * them as they are.
     * @type {{ folder: string, out: string, mirror: string, files: string[], current: boolean } | undefined}
     */
    this.diagrams = undefined;
    /** @type {NodeJS.Timeout | undefined} the render waiting for typing to pause */
    this.typing = undefined;
    /** @type {string | undefined} the file of the view on screen */
    this.showing = undefined;
    /** @type {vscode.Disposable[]} */
    this.disposables = [
      vscode.workspace.onDidSaveTextDocument((document) => {
        if (this.panel && this.isModelFile(document.uri)) this.render();
      }),
      // The model is rendered as typed, once typing pauses, from what the editors hold.
      vscode.workspace.onDidChangeTextDocument((event) => {
        if (!this.panel || !this.isModelFile(event.document.uri) || event.contentChanges.length === 0) return;
        clearTimeout(this.typing);
        this.typing = setTimeout(() => this.render(), TYPING_PAUSE);
      }),
      // A file closed without saving is the model as saved again.
      vscode.workspace.onDidCloseTextDocument((document) => {
        if (this.panel && this.isModelFile(document.uri)) this.render();
      }),
      vscode.window.onDidChangeActiveTextEditor((editor) => {
        // The preview follows the model being edited.
        if (!this.panel || !editor || editor.document.languageId !== 'sysml') return;
        const folder = modelOf(editor.document.uri);
        if (folder !== this.folder) this.show(folder);
      }),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (this.panel && event.affectsConfiguration('ortho')) this.render();
      }),
    ];
  }

  /** @param {vscode.Uri} uri */
  isModelFile(uri) {
    return uri.scheme === 'file' && uri.fsPath.endsWith('.sysml') && modelOf(uri) === this.folder;
  }

  /** Opens the preview beside the editor, on the given file's model or the active one's. */
  open(/** @type {vscode.Uri | undefined} */ uri) {
    const target = uri ?? vscode.window.activeTextEditor?.document.uri;
    if (!target || !target.fsPath.endsWith('.sysml')) {
      vscode.window.showInformationMessage('Open a .sysml file to preview its views.');
      return;
    }
    if (this.panel) {
      this.panel.reveal(vscode.ViewColumn.Beside, true);
    } else {
      const panel = vscode.window.createWebviewPanel(
        Preview.viewType,
        'Ortho preview',
        { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
        {},
      );
      this.adopt(panel, undefined);
    }
    this.show(modelOf(target));
  }

  /**
   * Takes over a panel, new or restored after VS Code restarts.
   * @param {vscode.WebviewPanel} panel
   * @param {string | undefined} folder
   */
  adopt(panel, folder) {
    this.panel = panel;
    panel.webview.options = {
      enableScripts: true,
      localResourceRoots: [this.outRoot(), vscode.Uri.joinPath(this.context.extensionUri, 'media')],
    };
    panel.webview.html = this.page(panel.webview);
    panel.onDidDispose(() => {
      this.panel = undefined;
      this.folder = undefined;
      this.diagrams = undefined;
      this.updateContext();
      this.clearProblems();
    });
    panel.webview.onDidReceiveMessage((message) => {
      if (message?.type === 'renderAgain') this.render();
      if (message?.type === 'showing' && typeof message.file === 'string') this.showing = message.file;
      if (message?.type === 'save') this.saveShown();
      if (message?.type === 'saveAll') this.saveAll();
      if (message?.type === 'open') this.openSource(message.file, message.line);
      if (message?.type === 'openLink') this.openLink(message.href);
      if (message?.type === 'install') vscode.env.openExternal(vscode.Uri.parse(INSTALL_URL));
      if (message?.type === 'settings') vscode.commands.executeCommand('workbench.action.openSettings', 'ortho.path');
    });
    if (folder) this.show(folder);
  }

  /** @param {string} folder */
  show(folder) {
    if (folder !== this.diagrams?.folder) {
      this.diagrams = undefined;
      this.updateContext();
    }
    this.folder = folder;
    if (this.panel) this.panel.title = `Ortho: ${path.basename(folder)}`;
    this.clearProblems();
    this.render();
  }

  /**
   * Opens the line a clicked box marks, in the editor beside the preview: the one
   * showing the model, else the first column.
   * @param {unknown} file
   * @param {unknown} line
   */
  async openSource(file, line) {
    if (!this.folder || !this.cwd) return;
    const source = markedSource(this.cwd, this.folder, file, line);
    if (!source) return;
    const column =
      vscode.window.visibleTextEditors.find((editor) => editor.document.languageId === 'sysml')?.viewColumn ??
      vscode.ViewColumn.One;
    const editor = await vscode.window.showTextDocument(vscode.Uri.file(source.file), { viewColumn: column });
    const text = editor.document.lineAt(Math.min(source.line - 1, editor.document.lineCount - 1));
    const start = new vscode.Position(text.lineNumber, text.firstNonWhitespaceCharacterIndex);
    editor.selection = new vscode.Selection(start, text.range.end);
    editor.revealRange(text.range, vscode.TextEditorRevealType.InCenterIfOutsideViewport);
  }

  /**
   * Opens what a link in the table of requirements names, `../physical.sysml#L55`: the
   * table is written into `diagrams` in a copy of the model's folder, so its links lead
   * to the model's files from there.
   * @param {unknown} href
   */
  openLink(href) {
    if (!this.folder || typeof href !== 'string') return;
    const match = /^([^#]+)(?:#L(\d+))?$/.exec(href);
    if (!match) return;
    const file = path.resolve(this.folder, 'diagrams', decodeURIComponent(match[1]));
    this.openSource(file, match[2] ?? '1');
  }

  outRoot() {
    return vscode.Uri.joinPath(this.context.globalStorageUri, 'diagrams');
  }

  /** Where one model's diagrams are written: never into the user's workspace. */
  outFolder(/** @type {string} */ folder) {
    const key = crypto.createHash('sha256').update(folder).digest('hex').slice(0, 16);
    return vscode.Uri.joinPath(this.outRoot(), key).fsPath;
  }

  /** Renders the model shown, once more after the current render if a change came in. */
  async render() {
    if (!this.panel || !this.folder) return;
    if (this.rendering) {
      this.again = true;
      return;
    }
    this.rendering = true;
    try {
      do {
        this.again = false;
        const folder = this.folder;
        try {
          await this.renderOnce(folder);
        } catch (error) {
          // The page says why, rather than waiting on a render that never comes.
          const message = error instanceof Error ? error.message : String(error);
          this.post({
            type: 'rendered',
            model: path.basename(folder),
            folder,
            views: [],
            requirements: { byId: {}, byName: {} },
            failed: true,
            errors: [`The preview could not render the model: ${message}`],
            notes: [],
          });
        }
      } while (this.again && this.panel && this.folder);
    } finally {
      this.rendering = false;
    }
  }

  /** @param {string} folder */
  async renderOnce(folder) {
    clearTimeout(this.typing);
    const ortho = orthoOf(this.context);
    const theme = vscode.workspace.getConfiguration('ortho').get('theme', 'light');
    // Each render gets a folder of its own, so the views of the last render that
    // worked stay on screen while the model does not load.
    const base = this.outFolder(folder);
    const stamp = `${Date.now()}`;
    this.post({ type: 'busy' });
    // Each diagram names its model file relative to where ortho runs: from the
    // workspace folder, as `examples/survey-drone/logical.sysml`. ortho renders a copy
    // of the model's files, with what the editors hold, laid out under `root` as they
    // are under `cwd`, so it names them alike; its table of requirements is written
    // into `diagrams` beside them, as `ortho render -o diagrams` would write it.
    const cwd = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(folder))?.uri.fsPath ?? folder;
    const root = path.join(base, stamp, 'model');
    /** @type {Map<string, string>} */
    const typed = new Map();
    for (const document of vscode.workspace.textDocuments) {
      const uri = document.uri;
      if (uri.scheme === 'file' && uri.fsPath.endsWith('.sysml') && modelOf(uri) === folder) {
        typed.set(uri.fsPath, document.getText());
      }
    }
    let mirror;
    try {
      mirror = mirrorModel(folder, cwd, root, typed);
    } catch {
      // A folder gone, or not readable: nothing to render.
      return;
    }
    const out = path.join(mirror, 'diagrams');
    const run = await runOrtho(ortho, mirror, out, theme, root);
    // The boxes name their files from where ortho ran.
    if (folder === this.folder) this.cwd = cwd;
    const report = readReport(run.stdout, run.stderr);
    // What ortho says of a file of the copy, it says of the model's own.
    const real = (/** @type {string} */ file) => {
      const resolved = path.resolve(root, file);
      const inside = path.relative(mirror, resolved);
      return inside.startsWith('..') || path.isAbsolute(inside) ? resolved : path.join(folder, inside);
    };
    for (const problem of report.problems) problem.file = real(problem.file);
    // Where each requirement is declared, for its box in the table to open, read from
    // the copy before a render that wrote nothing is removed.
    const sources = fs
      .readdirSync(mirror)
      .filter((name) => name.endsWith('.sysml'))
      .map((name) => ({
        file: path.relative(cwd, path.join(folder, name)).split(path.sep).join('/'),
        text: readText(path.join(mirror, name)),
      }));
    if (report.written.length > 0) this.shown.set(base, stamp);
    keepOnly(base, this.shown.get(base) ?? '');
    if (!this.panel || folder !== this.folder) return;
    if (run.missing) {
      this.post({ type: 'missing', ortho });
      return;
    }
    this.setProblems(folder, report.problems);
    const files = report.written.map((written) => path.basename(written.file));
    if (files.length > 0) {
      this.diagrams = { folder, out, mirror, files, current: true };
    } else if (this.diagrams) {
      // The last views stay on screen, faded, but no longer match the model.
      this.diagrams.current = false;
    }
    this.updateContext();
    const titles = tabTitles(report.written.map((written) => written.file));
    const views = report.written.map((written, index) => {
      const text = readText(path.join(out, files[index]));
      const markdown = files[index].endsWith('.md');
      return {
        file: files[index],
        title: titles[index],
        heading: viewTitle(written.file),
        summary: written.summary,
        svg: markdown ? '' : text,
        markdown: markdown ? text : '',
      };
    });
    const failed = run.code !== 0;
    const errors = report.problems.filter((problem) => problem.severity === 'error');
    this.post({
      type: 'rendered',
      model: path.basename(folder),
      folder,
      views,
      requirements: requirementLines(sources),
      failed,
      errors: errors.map((problem) => `${path.basename(problem.file)} line ${problem.line}: ${problem.message}`),
      notes: report.notes,
      theme,
    });
  }

  /** Shows the commands that save diagrams only while there are diagrams to save. */
  updateContext() {
    vscode.commands.executeCommand('setContext', 'ortho.hasDiagrams', Boolean(this.panel && this.diagrams));
  }

  /**
   * The views on screen, with each file's bytes, read now so that a render while a
   * dialog is open cannot change what is saved. None while the model does not load,
   * since the views shown then are from before the last change. A table of
   * requirements is given as a function of the folder it is saved to, since its links
   * lead from there to the model.
   * @returns {Promise<{ folder: string, files: { name: string, bytes: (to: string) => Uint8Array }[] } | undefined>}
   */
  async diagramsToSave() {
    const diagrams = this.diagrams;
    if (!diagrams) {
      vscode.window.showInformationMessage('There are no views to save yet.');
      return undefined;
    }
    if (!diagrams.current) {
      vscode.window.showWarningMessage(
        'The model does not load now, so the views shown no longer match it. Fix its problems, then save.',
      );
      return undefined;
    }
    const files = [];
    for (const name of diagrams.files) {
      const bytes = await vscode.workspace.fs.readFile(vscode.Uri.file(path.join(diagrams.out, name)));
      if (!name.endsWith('.md')) {
        files.push({ name, bytes: () => bytes });
        continue;
      }
      const markdown = new TextDecoder().decode(bytes);
      const real = (/** @type {string} */ file) => path.join(diagrams.folder, path.relative(diagrams.mirror, file));
      const relinked = (/** @type {string} */ to) => relinkMarkdown(markdown, diagrams.out, to, real);
      files.push({ name, bytes: (/** @type {string} */ to) => new TextEncoder().encode(relinked(to)) });
    }
    return { folder: diagrams.folder, files };
  }

  /** The folder the diagrams of a model were last saved to, else the model's own. */
  saveFolder(/** @type {string} */ model) {
    /** @type {Record<string, string>} */
    const folders = this.context.workspaceState.get(SAVE_FOLDERS, {});
    return folders[model] ?? model;
  }

  /** @param {string} model @param {string} folder */
  async rememberSaveFolder(model, folder) {
    /** @type {Record<string, string>} */
    const folders = this.context.workspaceState.get(SAVE_FOLDERS, {});
    await this.context.workspaceState.update(SAVE_FOLDERS, { ...folders, [model]: folder });
  }

  /** Saves the view on screen, a diagram as SVG or the table of requirements as Markdown, as a file the user names. */
  async saveShown() {
    const diagrams = await this.diagramsToSave();
    if (!diagrams) return;
    const file = diagrams.files.find((candidate) => candidate.name === this.showing) ?? diagrams.files[0];
    const markdown = file.name.endsWith('.md');
    const target = await vscode.window.showSaveDialog({
      defaultUri: vscode.Uri.file(path.join(this.saveFolder(diagrams.folder), file.name)),
      filters: markdown ? { Markdown: ['md'] } : { SVG: ['svg'] },
      title: `Save ${viewTitle(file.name)}`,
    });
    if (!target) return;
    await vscode.workspace.fs.writeFile(target, file.bytes(path.dirname(target.fsPath)));
    await this.rememberSaveFolder(diagrams.folder, path.dirname(target.fsPath));
    vscode.window.showInformationMessage(`Saved ${vscode.workspace.asRelativePath(target)}.`);
  }

  /**
   * Saves every view into a folder the user picks, each file named, and written, as
   * `ortho render` writes it there, so saving again replaces them as rendering again
   * would.
   */
  async saveAll() {
    const diagrams = await this.diagramsToSave();
    if (!diagrams) return;
    const picked = await vscode.window.showOpenDialog({
      canSelectFiles: false,
      canSelectFolders: true,
      canSelectMany: false,
      openLabel: 'Save Here',
      title: `Where should the views of ${path.basename(diagrams.folder)} go?`,
      defaultUri: vscode.Uri.file(this.saveFolder(diagrams.folder)),
    });
    if (!picked?.[0]) return;
    const target = picked[0];
    for (const file of diagrams.files) {
      await vscode.workspace.fs.writeFile(vscode.Uri.joinPath(target, file.name), file.bytes(target.fsPath));
    }
    await this.rememberSaveFolder(diagrams.folder, target.fsPath);
    const count = diagrams.files.length;
    vscode.window.showInformationMessage(
      `Saved ${count} view${count === 1 ? '' : 's'} to ${vscode.workspace.asRelativePath(target)}.`,
    );
  }

  /**
   * @param {string} folder
   * @param {import('./ortho').Problem[]} found
   */
  setProblems(folder, found) {
    this.clearProblems();
    /** @type {Map<string, vscode.Diagnostic[]>} */
    const byFile = new Map();
    for (const problem of found) {
      const file = path.resolve(folder, problem.file);
      const line = Math.max(0, problem.line - 1);
      const text = vscode.workspace.textDocuments.find((document) => document.uri.fsPath === file);
      // ortho reports a line, not a column: the line's text is marked, from its indent.
      const lineText = text && line < text.lineCount ? text.lineAt(line) : undefined;
      const range = lineText
        ? new vscode.Range(line, lineText.firstNonWhitespaceCharacterIndex, line, lineText.range.end.character)
        : new vscode.Range(line, 0, line, 1000);
      const severity =
        problem.severity === 'error' ? vscode.DiagnosticSeverity.Error : vscode.DiagnosticSeverity.Warning;
      const diagnostic = new vscode.Diagnostic(range, problem.message, severity);
      diagnostic.source = 'ortho';
      byFile.set(file, [...(byFile.get(file) ?? []), diagnostic]);
    }
    for (const [file, diagnostics] of byFile) {
      const uri = vscode.Uri.file(file);
      this.problems.set(uri, diagnostics);
      this.reported.push(uri);
    }
  }

  clearProblems() {
    for (const uri of this.reported) this.problems.delete(uri);
    this.reported = [];
  }

  /** @param {object} message */
  post(message) {
    this.panel?.webview.postMessage(message);
  }

  /** @param {vscode.Webview} webview */
  page(webview) {
    const nonce = crypto.randomBytes(16).toString('base64');
    const media = (/** @type {string} */ name) =>
      webview.asWebviewUri(vscode.Uri.joinPath(this.context.extensionUri, 'media', name));
    return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource}; style-src ${webview.cspSource}; script-src 'nonce-${nonce}';">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<link rel="stylesheet" href="${media('preview.css')}">
<title>Ortho preview</title>
</head>
<body>
<header>
  <nav id="tabs" role="tablist"></nav>
  <span id="status" role="status"></span>
  <span id="actions" hidden>
    <select id="zoom" aria-label="Zoom"></select>
    <button type="button" id="save-one" title="Save the view shown as an SVG file">Save SVG…</button>
    <button type="button" id="save-all" title="Save every view into a folder">Save all…</button>
  </span>
</header>
<section id="messages"></section>
<main id="diagram"></main>
<script nonce="${nonce}" src="${media('markdown.js')}"></script>
<script nonce="${nonce}" src="${media('levels.js')}"></script>
<script nonce="${nonce}" src="${media('zoom.js')}"></script>
<script nonce="${nonce}" src="${media('preview.js')}"></script>
</body>
</html>`;
  }

  dispose() {
    clearTimeout(this.typing);
    this.panel?.dispose();
    for (const disposable of this.disposables) disposable.dispose();
  }
}

module.exports = { activate, deactivate };
