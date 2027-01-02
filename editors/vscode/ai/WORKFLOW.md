<!-- Copied from ortho's ai/WORKFLOW.md by `cargo xtask vscode-grammar`. -->

This page tells you, an AI agent, how to work with a SysML v2 model. The `.sysml` files in one folder are one model. ortho reads them together and draws the views that the model declares. Before you write, read these three files fully, because this page does not repeat their rules:

- [VIEWS.md](VIEWS.md): what belongs in each view, and how to write names and text
- [LANGUAGE.md](LANGUAGE.md): the SysML v2 to write, and the problem codes
- [MISTAKES.md](MISTAKES.md): frequent mistakes, with the correct text

There are three complete models in https://github.com/ola-coding/ortho/tree/main/examples. Use them to see how to write a model, not what to put in yours.

## Start a model with the user

The user makes the decisions. You ask, draft and check. Make one view at a time, in the sequence that VIEWS.md gives.

**In each view:**

1. Ask a maximum of three questions, and then one round to clarify. Then go to the next view.
2. Give two to four answers to choose from for each question. Put the answer that you recommend first. Tell what each answer leads to. The user can choose more than one, or write a different answer.
3. If a question stays open, mark the element `@StatusInfo { status = StatusKind::tbd; }`. Do not ask again until you cannot continue without the answer.
4. Compare each answer with the earlier answers. If two do not agree, tell the user and suggest a solution. If a request has two meanings, tell which one you use.
5. Check the model and show the view to the user. Tell in a few lines what came from the user and what you assumed.

**To show a view,** give a link to its `.sysml` file, which the Ortho extension shows in VS Code. Also write the website: `ortho site <model folder> -o <a folder beside it>`. The first time, open `index.html` in the browser of the user yourself, because an editor opens a link to it as text. After that, write to the same folder, and the user loads the page again. Do not make PNG files or screenshots.

**First make all views, then add details.** In the first pass, do not search the web, read standards or ask for product models. Use what the user tells you and what you know. When all views are there, list what to examine next, and let the user choose. Start with what can change the design most.

### Use cases

Ask these three questions, and nothing about parts:

1. *Who will use the system? What do they want to do that they cannot do well today?*
2. *When they are satisfied, what do they have that they did not have before? What else do they want from it on a different day?*
3. *What must we build, what do you have or buy, and what is already decided?*

Write the answers in a table: actor, goal, result, and problem today. Do the tests in VIEWS.md on each line. Show the table, and ask one time if a person or a goal is missing.

### Requirements

Start the requirements together with the use cases, and update them after each answer. In the first pass, about ten are sufficient: what the user asked for, and the two or three values that decide the design. Show all values that you assumed in one short table. Ask only about those two or three.

If the user has requirements in DOORS, Polarion, Excel or CSV, import them: `ortho import <file> -o <model folder>`.

### Functions

1. Write one use of the system from start to end, in five to eight steps. Ask the user what is different for them.
2. At each step, ask yourself: *What must the system do now?* Write each answer as a function.
3. Merge and group the functions, and do the tests in VIEWS.md.
4. Show the tree. Ask: *Is a function missing? Is one not necessary?*

### Software and hardware

1. Ask about platforms before you choose one:
   - What do people use: a phone, a tablet, a PC, a browser or a special device?
   - Where does the system run: in the cloud, on own servers or in the device?
   - What can prevent a solution: an approval, a license, a budget or no network?
2. Offer two or three complete solutions of different kinds in one table: what runs where, advantages, disadvantages, and what each needs from others. Tell which one you recommend, and why.
3. Search only for a fact that can prevent the solution that the user prefers.
4. Draw the software and the hardware after the user chooses. If the user only tells you to continue, use the solution that you recommend and mark it TBC. Write the reason in the `doc`.

Do the same for a computer, a framework or an expensive part.

### Late changes and the end

If the user asks for something new, update the use cases, the requirements and the functions before the parts. A scenario often shows a missing requirement. Thus, draw the process view before you tell the user that the requirements are complete.

At the end, compare the text of each requirement with the design, because ortho cannot do this. Then list your assumptions. Tell the user that *satisfied* means that the design has an answer to the requirement, not that a test was done.

To continue on a different day, look for the missing views and for the values marked TBD, TBR or TBC.

## Check your work

After each change, run:

```sh
ortho check <model folder>
```

It gives each problem with its file, line and code. With `--format json`, it gives JSON. Fix every error and every warning before you finish.

- **Find the cause.** Never delete or comment out the line a problem points at. If a name is not found, its element usually has a new name. Find it and correct each reference in all files.
- **`view-too-big`:** the view is too big for its page. Divide it as VIEWS.md tells you. Never merge, rename or delete elements to make it fit. A function tree with a maximum of seven top functions stays in one view, also if it has this note.
- **`requirement-not-met`:** this is a result, not always a mistake. Do not change the requirement or the value. Tell the user the two values. People decide what to change.

Run `ortho render` only if the user asks for SVG files, or to update those in the model folder.

## Tell what you know and what you assumed

- Do not invent values. If you assume one, tell the user, and mark it: `@StatusInfo { status = StatusKind::tbr; }` on a requirement, or a note in the `doc` of other elements.
- Tell the user that a check is clean only after you ran it.
- If no view shows something that you wrote, tell the user. Do not change its type to get it drawn.
- Use the terms of the model in your answers. Explain a term the first time if the user possibly does not know it.

## Review a model

If the user asks for a review, do not change the model.

1. Run `ortho check`, and report each error and warning.
2. Look for what ortho cannot find: the mistakes in MISTAKES.md that ortho does not report, and the rules in VIEWS.md.
3. Report each problem with its file, its line and your suggestion.
