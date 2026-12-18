# PlantUML for Lathe

Syntax highlighting, an outline of what each diagram declares, and live previews of PlantUML diagrams in a tab beside the editor. Open a `.puml`, `.plantuml`, `.pu`, `.iuml` or `.wsd` file and click the preview button in the editor toolbar, or run **PlantUML: PlantUML Preview** from the command palette. The preview redraws when you stop typing, unsaved edits included.

Needs Lathe 1.31.0-beta or 1.32.0 or later, which can show images in extension views.

## Syntax

Highlighting comes from [tree-sitter-plantuml](https://github.com/paterschris/tree-sitter-plantuml), a grammar written for this: `'` is only a comment at the start of a line, messages after an arrow's `:` stay text, multi-line notes and legends are text up to their `end`, and anything it doesn't know can't spill into the rest of the file. It colors class members, block labels, activity conditions, swimlanes, the preprocessor and mind map items, and `@startjson`/`@startyaml` bodies as JSON and YAML.

The outline lists each diagram's classes, participants, components and other declarations. Typing indents after a line that opens a block (`alt`, `if`, `{`, a multi-line `note`) and outdents its `end`, `else` or `}`.

Uninstall Zed's `plantuml` extension first; both define the PlantUML language.

## Rendering

By default it runs PlantUML on your machine, so your diagrams never leave it. Install it first:

```sh
brew install plantuml        # macOS
sudo apt install plantuml    # Debian, Ubuntu
```

- `!include` paths relative to the file work, unsaved edits and all.
- Files with several `@startuml` blocks show every diagram, one under the other.
- A syntax error shows PlantUML's message above its error image.
- Diagrams are drawn in PlantUML's dark colors unless they set their own colors, always on their own background, so lines and labels stay readable on any theme.

### Settings

```json
"extension_settings": {
  "plantuml-preview": {
    // PlantUML's dark colors. "auto" (the default) uses them unless the
    // diagram sets its own colors (skinparam, !theme, <style>, !include, or a
    // #color on an element), since dark mode would put light text on its
    // light fills. `true` and `false` always or never use them. Local
    // rendering only.
    "dark_mode": "auto",

    // Run this plantuml.jar with `java -jar` instead of the `plantuml` command.
    "jar": "/path/to/plantuml.jar",

    // Or send diagrams to a PlantUML server instead. Off by default: this
    // uploads the diagram's text. `!include` of local files won't work.
    "server": "https://www.plantuml.com/plantuml"
  }
}
```

## Permissions

- `ui:views` draws the preview, and `buffer:read` reads the file you're previewing.
- `process:exec` runs `plantuml` (or `java`, with the `jar` setting).

## Developing

```sh
cargo test
cargo build --release --target wasm32-wasip2
```

To try a local copy, click **Install Dev Extension** on the Extensions page and pick this folder.
