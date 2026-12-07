# Dialogue

Branching dialogue written as plain text in a subset of [Yarn Spinner](https://docs.yarnspinner.dev/)'s syntax, a runner that plays it through signals, and a dialogue box with a typewriter, portraits and choices. Scripts are compiled by Foundry itself, so there's nothing to install.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `DialogueGraph` | Resource | A script: typed into `Source`, or read from `SourceFile` (`.yarn`/`.txt`). `StartNode`, `Errors`, `Reload()`, `FromSource`/`FromFile`. |
| `DialogueRunner` | Node, `ISaveable` | Plays a graph: `Start`, `Advance`, `Choose`, `Stop`, `Wait`/`Resume`. Holds variables (`GetVariable`/`SetVariable`) and visit counts, calls your functions (`RegisterFunction`, `RegisterCallable`). |
| `DialogueBox` | PanelContainer | Shows a runner: name, portrait, typewriter text, choice buttons. Builds its own layout or uses yours. |
| `DialogueCharacter` | Resource | A speaker's `Name` (as written in the script), `DisplayName`, `Portrait`, `NameColor`. |
| `DialogueCompiler`, `DialogueSession` | C# classes | The engine-free compiler and interpreter behind the runner, for tools and tests. |

## Usage

1. Write a script. A `.yarn` file in your project works (**New Resource → DialogueGraph**, then set `SourceFile`), or type it straight into the graph's `Source`:

   ```
   title: Start
   ---
   Guard: Halt! Who goes there?
   -> A friend.
       Guard: Pass, friend.
   -> Pay the toll. <<if $gold >= 10>>
       <<set $gold to $gold - 10>>
       <<open_gate>>
   ===
   ```

2. Add a `DialogueRunner` and set its `Graph`. Add `DialogueCharacter`s to `Characters` for names, colours and portraits.
3. Add a `DialogueBox` to your UI and set its `Target` to the runner. On its own under a plain `Control` or `CanvasLayer`, it docks to the bottom of the screen.
4. Start the dialogue, e.g. when the player talks to the NPC, and react to events:

```csharp
runner.SetVariable("gold", inventory.Gold);
runner.EventTriggered += (name, args) =>
{
    if (name == "open_gate")
    {
        gate.Open();
    }
};
runner.Start();               // Graph at its start node, or Start(graph, "Node")
```

The player advances with `ui_accept` (`AdvanceAction`) or a click, and picks choices with the buttons or the number keys. To use your own UI instead of a `DialogueBox`, connect `LineStarted`, `ChoicesPresented` and `DialogueEnded`, and call `Advance()` and `Choose(index)`.

From GDScript, call the same members and pass every argument: `runner.Start(null, "")`, `runner.SetVariable("gold", 10)`, `runner.RegisterCallable("has_item", has_item)`.

Exported games only include non-resource files that match the export preset's *Filters to export non-resource files*, so add `*.yarn` there when you use `SourceFile`.

## Script format

A script is a list of nodes. Each has `key: value` headers (`title` is required; `tags` is read; others such as Yarn's `position` are ignored), `---`, a body, and `===`. A script with no `---` at all is one node called `Start`, which is handy for short scripts typed into the inspector.

| Syntax | Meaning |
|--------|---------|
| `Guard: Halt!` | A line spoken by `Guard`. Without `Name: `, it's narration. The colon must be followed by a space, so `It's 5:30.` has no speaker. |
| `You have {$gold} gold.` | Interpolation: any expression in braces. |
| `Halt! #line:guard_halt #angry` | Tags at the end of a line or option. `#line:id` is the localization key. |
| `-> Text` | An option. Consecutive options at the same indentation form one choice; each option's body is indented below it. Nesting works. |
| `-> Text <<if $gold >= 10>>` | An option that's only available when the condition holds. |
| `<<if expr>>` … `<<elseif expr>>` … `<<else>>` … `<<endif>>` | Conditional lines. Indentation inside is free. |
| `<<set $gold to $gold - 10>>` | Sets a variable (`=` works too). A variable keeps its type: a number can't become a string. |
| `<<declare $met = false>>` | A variable's starting value. Declarations apply wherever they are in the script, when a dialogue starts, to variables that have no value yet. A trailing `as Type` is ignored. |
| `<<jump Node>>` | Continues in another node. |
| `<<stop>>` | Ends the dialogue. |
| `<<wait 1.5>>` | Pauses for that many seconds. |
| `<<any_name args…>>` | An event: `EventTriggered("any_name", args)`. Arguments are split on spaces; quote one to keep its spaces (`"big boom"`), and use `{…}` to interpolate. |
| `// comment` | Ignored, on its own line or after anything. |
| `\{`, `\#`, `\\`, `\/` | A literal character. |

**Expressions** have numbers (`10`, `2.5`), strings (`"text"`), `true`/`false`, `$variables` and function calls. Operators, from lowest precedence: `or ||`, `xor ^`, `and &&`, `== != eq neq is`, `< <= > >= lt lte gt gte`, `+ -`, `* / %`, and unary `not ! -`. `+` joins strings, and a string with anything else. `and`/`or` short-circuit.

**Functions:** `visited("Node")` (true once the dialogue has left that node), `visited_count("Node")`, and any you register.

**Not supported** from Yarn Spinner: line groups (`=>`), `<<once>>`, `<<detour>>`/`<<return>>`, enums, node groups (`when:`), smart variables, inline line conditions, shadow lines and markup (`[b]` reaches the `DialogueBox`, which renders BBCode instead). The syntax of the first four fails to compile with an error at its line. Yarn's other built-in functions (`random`, `dice`, …) fail when called unless you register them.

## Semantics

- **Compiling** happens when a graph is first used. Every error is pushed to the debugger as `path:line: message`, and a graph with errors doesn't start. `<<jump>>` targets and literal `visited("…")` nodes are checked at compile time.
- **Errors at run time** (an unset variable, a type mismatch, an unknown function, division by zero) push an error as `path:line: message` too, and end the dialogue. Comparing values of different types is an error, as is a condition that isn't a bool.
- **Steps:** a line waits for `Advance()`. A choice waits for `Choose(index)`, where `index` is the position in `CurrentChoices` (and in `ChoicesPresented`). An event doesn't wait: the dialogue continues as soon as the `EventTriggered` handlers return, unless one calls `Wait()`; `Resume()` continues it. When none of a choice's options is available, the choice is skipped.
- **Unavailable options** are left out, or presented disabled with `ShowUnavailableChoices`.
- **Variables** are named without the `$` in code (`GetVariable("gold")`; a leading `$` is accepted). They're bools, numbers (doubles; whole numbers read back as `int` Variants) or strings, and they outlive a dialogue: they belong to the runner, so share one runner between NPCs whose conversations share state. `VariableChanged` reports every change.
- **Visits** count when the dialogue *leaves* a node (by ending, `<<stop>>` or `<<jump>>`), as in Yarn, so `visited("Start")` is false during the first visit.
- **Localization:** a line or option with `#line:id` is shown as `TranslationServer.Translate(id)` when a translation exists, otherwise as written. Translations may use `{…}` interpolation. `DialogueCharacter.DisplayName` is translated too.
- **Saving:** the runner is an `ISaveable` (add it to the `saveable` group) that stores its variables and visit counts.
- **Re-entrancy:** handlers may call `Advance`, `Choose`, `Stop` or `Start` from inside the runner's signals.
- **DialogueBox:** `CharactersPerSecond` 0 shows lines at once. The first advance press finishes the typing, the next one advances. `AutoAdvanceDelay` advances on its own after a fully shown line. The first available choice gets keyboard focus. Advancing listens in `_UnhandledInput`, so a focused button elsewhere gets the key first; release focus when a dialogue starts if that's a problem. Line text is BBCode.

## Extending

- **Game-backed variables:** subclass `DialogueRunner` and override `TryReadVariable`/`WriteVariable` (they take `Variant`s), e.g. to map `$gold` to the inventory. Call the base methods for the rest.
- **Conditions on game state:** `runner.RegisterFunction("has_item", (string id) => inventory.Has(id))`, then `<<if has_item("key")>>`. Parameters and results may be `double`, `float`, `int`, `long`, `bool` or `string`; parameters with defaults are optional.
- **Commands:** handle `EventTriggered`, or override `HandleEvent(DialogueEvent)` to run built-in ones of your own (call the base method for `<<wait>>` and the signal).
- **Localization source:** override `Localize(lineId)`.
- **Look:** assign your own `TextLabel`, `NameLabel`, `Portrait` and `ChoiceContainer` under *Custom Layout*, or style the default with a `Theme`. Override `CreateChoiceButton` for custom buttons, `GetPortrait` to pick a portrait by tag (`#angry`), or `ShowLine` for other effects. `TypingFinished` fires when a line is fully shown, e.g. for a "continue" arrow.
- **Without the scene tree:** `DialogueCompiler.Compile(text)` and `new DialogueSession().Start(program, "Start")` run a script in plain C#, e.g. to lint every script in a test. The session holds the variables, visit counts and functions; its values are `double`, `bool` or `string`.
