'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { instructionFiles, targetFolders, DESCRIPTION, SKILL } = require('../src/instructions');

const repository = path.join(__dirname, '..', '..', '..');
const read = (name) => fs.readFileSync(path.join(__dirname, '..', 'ai', `${name}.md`), 'utf8');
const ai = Object.fromEntries(['LANGUAGE', 'VIEWS', 'WORKFLOW', 'MISTAKES', 'AGENTS'].map((name) => [name, read(name)]));
const files = instructionFiles(ai);
const byPath = Object.fromEntries(files.map((file) => [file.path, file.content]));
const skill = byPath[`.claude/skills/${SKILL}/SKILL.md`];
const copilot = byPath['.github/instructions/sysml-v2.instructions.md'];

test('writes a skill with its references, Copilot instructions, and an AGENTS.md', () => {
  assert.deepEqual(Object.keys(byPath), [
    '.claude/skills/sysml-v2-ortho/SKILL.md',
    '.claude/skills/sysml-v2-ortho/LANGUAGE.md',
    '.claude/skills/sysml-v2-ortho/VIEWS.md',
    '.claude/skills/sysml-v2-ortho/MISTAKES.md',
    '.github/instructions/sysml-v2.instructions.md',
    'AGENTS.md',
  ]);
  assert.equal(byPath['.claude/skills/sysml-v2-ortho/LANGUAGE.md'], ai.LANGUAGE);
  assert.match(copilot, /^---\napplyTo: "\*\*\/\*\.sysml"\n---\n/);
});

// The Agent Skills format: a name that is the folder's, lower case and hyphens, and a
// description of at most 1024 characters with no angle brackets.
test('the skill is a valid Agent Skill', () => {
  const front = skill.match(/^---\nname: (.*)\ndescription: (.*)\n---\n/);
  assert.ok(front, 'frontmatter');
  assert.equal(front[1], SKILL);
  assert.match(front[1], /^[a-z0-9]+(-[a-z0-9]+)*$/);
  assert.equal(front[2], DESCRIPTION);
  assert.ok(DESCRIPTION.length <= 1024);
  assert.doesNotMatch(DESCRIPTION, /[<>]/);
});

test('every relative link in what is written leads to a file that is written', () => {
  for (const file of files) {
    for (const [, target] of file.content.matchAll(/\]\(([^)#]+)(#[^)]*)?\)/g)) {
      if (/^https?:/.test(target)) continue;
      const to = path.posix.normalize(path.posix.join(path.posix.dirname(file.path), target));
      assert.ok(to in byPath, `${file.path} links to ${target}`);
    }
  }
});

test('tells the agent to check its work with ortho and to fix the cause, not the line', () => {
  for (const content of [skill, copilot]) {
    assert.match(content, /ortho check <model folder>/);
    assert.match(content, /Fix every error and every warning before you finish/);
    assert.match(content, /Never delete or comment out the line a problem points at/);
  }
});

test('tells the agent to split a view too big for its page, never to drop elements', () => {
  for (const content of [skill, copilot, byPath['AGENTS.md']]) {
    assert.match(content, /too (wide|big) for|fit its page/);
    assert.match(content, /[Nn]ever (merge|drop)/);
  }
});

// Copilot reads its instructions only beside a .sysml file, and a new model has none,
// so the skill's description and AGENTS.md say it too.
test('tells the agent to start a model with the user, one view at a time', () => {
  for (const content of [skill, copilot]) assert.match(content, /\n## Start a model with the user\n/);
  assert.match(DESCRIPTION, /help someone start a model from scratch/);
  assert.match(byPath['AGENTS.md'], /To start one with the user, ask, draft and draw one view at a time/);
});

test('carries all the references in the Copilot instructions, a heading level deeper', () => {
  assert.match(copilot, /\n## The six views\n/);
  assert.match(copilot, /\n## The SysML v2 that ortho reads\n/);
  assert.match(copilot, /\n### Logical view\n/);
  assert.match(copilot, /\n## Mistakes to avoid\n/);
  assert.doesNotMatch(copilot, /<!-- Copied/);
  // A line starting with # inside a code block is SysML, not a heading.
  const fenced = instructionFiles({ ...ai, LANGUAGE: '# Title\n\n```sysml\n#refinement dependency A to B;\n```\n' });
  const text = fenced.find((file) => file.path.endsWith('.instructions.md')).content;
  assert.match(text, /\n## Title\n/);
  assert.match(text, /\n#refinement dependency A to B;\n/);
});

test('writes AGENTS.md only where no other agent file is', () => {
  const agents = files.find((file) => file.path === 'AGENTS.md');
  assert.deepEqual(agents.unlessAny, ['AGENTS.md', 'AGENT.md', 'CLAUDE.md', 'GEMINI.md']);
  assert.match(agents.content, /^# SysML v2 models\n/);
  assert.match(agents.content, /\.claude\/skills\/sysml-v2-ortho\/SKILL\.md/);
});

// What the instructions say is written once, in the repository; the extension carries
// copies, which `cargo xtask vscode-grammar` writes and CI checks are current.
test('carries current copies of the files it is written from', () => {
  for (const [name, from] of [
    ['LANGUAGE', 'LANGUAGE.md'],
    ['VIEWS', 'VIEWS.md'],
    ['WORKFLOW', 'ai/WORKFLOW.md'],
    ['MISTAKES', 'ai/MISTAKES.md'],
    ['AGENTS', 'ai/AGENTS.md'],
  ]) {
    const original = fs.readFileSync(path.join(repository, from), 'utf8');
    assert.ok(ai[name].startsWith(`<!-- Copied from ortho's ${from} `), name);
    const strip = (text) => text.replace(/\]\([^)]*\)/g, '](…)');
    assert.equal(strip(ai[name].replace(/^<!--.*?-->\n\n/, '')), strip(original), name);
  }
});

// Where Add AI Instructions offers to write: the open folders first, where every agent
// working in the window reads them, then the model's folder, if it is another.
const root = path.join(path.sep, 'home', 'ola', 'ortho');
const folder = (...parts) => ({ name: parts.at(-1), fsPath: path.join(root, ...parts) });
const ortho = { name: 'ortho', fsPath: root };

test('offers the open folder alone when the model is there', () => {
  assert.deepEqual(targetFolders([ortho], ortho), [{ ...ortho, description: 'the open folder, where the model is' }]);
});

test("offers the model's folder after the open folder it is in", () => {
  const coffee = folder('examples', 'coffee-machine');
  assert.deepEqual(targetFolders([ortho], coffee), [
    { ...ortho, description: 'the open folder' },
    {
      ...coffee,
      description: "the model's folder, ortho/examples/coffee-machine",
      detail: 'Agents read them here once this folder is opened, or an agent starts in it.',
    },
  ]);
});

test("names a model's folder outside the open folders by its whole path", () => {
  const elsewhere = { name: 'drone', fsPath: path.join(path.sep, 'tmp', 'drone') };
  const targets = targetFolders([ortho], elsewhere);
  assert.deepEqual(
    targets.map((target) => target.description),
    ['the open folder', `the model's folder, ${elsewhere.fsPath}`],
  );
  // A folder beside the open one, whose name only starts like it, is not in it.
  const beside = { name: 'orthodox', fsPath: path.join(path.sep, 'home', 'ola', 'orthodox') };
  assert.equal(targetFolders([ortho], beside).at(-1)?.description, `the model's folder, ${beside.fsPath}`);
});

test('offers every open folder, and the model with no folder open', () => {
  const docs = { name: 'docs', fsPath: path.join(path.sep, 'home', 'ola', 'docs') };
  assert.deepEqual(
    targetFolders([ortho, docs], undefined).map((target) => target.name),
    ['ortho', 'docs'],
  );
  assert.deepEqual(
    targetFolders([], ortho).map((target) => target.description),
    [`the model's folder, ${root}`],
  );
});
