// @ts-check
// ortho as a language server, `ortho lsp`, for what the editor does with names: go to
// definition. The preview and the Problems panel come from `ortho render`, run by
// extension.js, so the server is asked for neither its page nor its problems.
'use strict';

const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

class Server {
  constructor() {
    /** @type {LanguageClient | undefined} */
    this.client = undefined;
    /** Starts and stops one at a time, in the order asked. */
    this.queue = Promise.resolve();
    /** @type {vscode.LogOutputChannel | undefined} what each server started says, in one channel */
    this.output = undefined;
  }

  /**
   * Starts `ortho lsp` with this ortho, in place of any started before.
   * @param {string} ortho
   */
  start(ortho) {
    return this.after(async () => {
      await this.end();
      this.output ??= vscode.window.createOutputChannel('Ortho', { log: true });
      const client = new LanguageClient(
        'ortho',
        'Ortho',
        { command: ortho, args: ['lsp'] },
        {
          documentSelector: [{ scheme: 'file', language: 'sysml' }],
          initializationOptions: { page: false, problems: false },
          outputChannel: this.output,
        },
      );
      try {
        await client.start();
        this.client = client;
      } catch (error) {
        // The preview says when it cannot run ortho, and how to point at another.
        this.output.error(`ortho lsp did not start: ${error}`);
      }
    });
  }

  stop() {
    return this.after(async () => {
      await this.end();
      this.output?.dispose();
      this.output = undefined;
    });
  }

  /** @param {() => Promise<void>} step */
  after(step) {
    this.queue = this.queue.then(step, step);
    return this.queue;
  }

  async end() {
    const client = this.client;
    this.client = undefined;
    if (client) await client.stop().catch(() => {});
  }
}

module.exports = { Server };
