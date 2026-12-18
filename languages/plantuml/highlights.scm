; Capture names follow Lathe's (and Zed's) themes. When patterns overlap,
; the later one wins, so general rules come first and specific ones after.

; General.

[
  (comment)
  (block_comment)
] @comment

(keyword) @keyword

(inline_keyword) @keyword

(directive_name) @preproc

(string) @string

(escape_sequence) @string.escape

(action) @string

(bracketed) @string.special

(stereotype) @attribute

(color) @constant

[
  (number)
  (date)
] @number

(arrow) @operator

(list_marker) @punctuation.list_marker

(swimlane) @label

(separator) @title

(delay) @comment

(spacing) @punctuation.special

(raw_body) @embedded

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ","
  ";"
  ":"
] @punctuation.delimiter

"=" @operator

; Text.

(diagram_start
  name: (rest_of_line) @title)

(raw_diagram
  name: (rest_of_line) @title)

(tree_diagram
  name: (rest_of_line) @title)

(text_line
  text: (text) @title)

(text_block
  body: (block_body) @title)

(legend
  body: (block_body) @string)

(note
  body: (block_body) @string)

(message
  text: (text) @string)

(include
  path: (path) @string.special)

; Escapes inside text keep their own color.
(text
  (escape_sequence) @string.escape)

; Names.

; Endpoints of an arrow: `Alice -> Bob`, `A <|-- B`.
(statement
  (identifier) @type
  .
  (arrow))

(statement
  (arrow)
  .
  (identifier) @type)

; With a multiplicity or role between the name and the arrow:
; `PanelLayout "1" o-- "*" PanelRef`.
(statement
  (identifier) @type
  .
  (string)
  .
  (arrow))

(statement
  (arrow)
  .
  (string)
  .
  (identifier) @type)

; Use cases: `(Use the app)`, `User -> (Start)`.
(statement
  (parenthesized) @string.special
  .
  (arrow))

(statement
  (arrow)
  .
  (parenthesized) @string.special)

; What a declaration names: `class Foo`, `actor User`, `state Idle`.
(statement
  keyword: (keyword) @_keyword
  .
  [
    (identifier)
    (string)
    (parenthesized)
  ] @type
  (#any-of? @_keyword
    "abstract" "actor" "agent" "annotation" "archimate" "artifact" "boundary"
    "card" "circle" "class" "cloud" "collections" "component" "control"
    "database" "diamond" "entity" "enum" "exception" "file" "folder" "frame"
    "hexagon" "interface" "json" "label" "map" "metaclass" "namespace" "node"
    "object" "package" "participant" "person" "port" "portin" "portout"
    "protocol" "queue" "rectangle" "record" "stack" "state" "storage"
    "struct" "usecase" "activate" "deactivate" "destroy" "create"))

; `participant "Auth Server" as Auth`: the alias.
(_
  (inline_keyword) @_as
  .
  [
    (identifier)
    (parenthesized)
  ] @type
  (#eq? @_as "as"))

; The participants a note is attached to: `note right of Alice`.
(note
  (inline_keyword) @_of
  (identifier) @type
  (#any-of? @_of "of" "over"))

; Class bodies.

; Fields: `key: Type`, `+count: u32`.
(statement
  .
  (identifier) @property
  .
  ":")

(statement
  .
  (symbol)
  .
  (identifier) @property
  .
  ":")

; Visibility: `+`, `-`, `#`, `~` at the start of a member.
(statement
  .
  (symbol) @punctuation.special
  .
  [
    (identifier)
    "{"
  ]
  (#any-of? @punctuation.special "+" "-" "#" "~"))

; Types: after a field's `:`, and inside angle brackets (`Vec<PanelRef>`).
(statement
  ":"
  .
  (identifier) @type)

(statement
  (symbol) @_open
  .
  (identifier) @type
  (#eq? @_open "<"))

(parenthesized
  ":"
  .
  (identifier) @type)

; Java style members after a visibility marker: `- Object[] data`,
; `~ void helper()`. The last word is the member's name, the ones before it
; its type.
(statement
  .
  (symbol) @_visibility
  (identifier) @type
  .
  [
    (identifier)
    (bracketed)
    (symbol)
  ]
  (#any-of? @_visibility "+" "-" "#" "~"))

((statement
  .
  (symbol) @_visibility
  (identifier) @property
  .)
  (#any-of? @_visibility "+" "-" "#" "~"))

(statement
  "}"
  .
  (identifier) @type
  .
  (identifier))

; `{static}`, `{abstract}` and other modifiers. After the member rules,
; which would otherwise take them for a type.
(statement
  "{"
  .
  (identifier) @keyword
  .
  "}"
  (#any-of? @keyword "static" "abstract" "classifier" "field" "method"))

; Tuples inside angle brackets: `Vec<(PanelRef, SavedSide)>`.
(statement
  (symbol) @_open
  .
  (parenthesized
    (identifier) @type)
  (#eq? @_open "<"))

; Methods and their parameters: `+groups()`, `combine(target, moved)`.
(statement
  (identifier) @function
  .
  (parenthesized)
  (#not-any-of? @function "while" "not" "again"))

(statement
  (identifier) @_method
  .
  (parenthesized
    (identifier) @variable.parameter)
  (#not-any-of? @_method "while" "not" "again"))

(statement
  (identifier)
  .
  (parenthesized
    ":"
    .
    (identifier) @type))

; Group separators in class bodies: `.. Getters ..`, `-- Private --`.
(statement
  .
  (arrow)
  (identifier) @label
  (arrow)
  .)

; Control flow.

; The label of an `alt`, `loop` or `group` block.
(block_label
  label: (text) @label)

; An activity's `else (no)` is a branch label, like `then (yes)`.
(block_label
  label: (text) @string
  (#match? @string "^\\s*\\("))

(statement
  keyword: (keyword) @_keyword
  (identifier) @label
  (#any-of? @_keyword "ref" "newpage" "partition"))

; Conditions and branch labels: `if (ready?) then (yes)`, `endwhile (done)`.
(statement
  keyword: (keyword) @_keyword
  .
  (parenthesized) @string
  (#any-of? @_keyword
    "if" "elseif" "while" "endwhile" "repeat" "switch" "case" "endif"
    "backward"))

; `repeat while (more?) is (yes) not (no)`, `fork again`, `split again`.
(statement
  keyword: (keyword) @_keyword
  (identifier) @keyword
  (#any-of? @_keyword "repeat" "fork" "split")
  (#any-of? @keyword "while" "again"))

(statement
  (identifier) @_while
  .
  (parenthesized) @string
  (#eq? @_while "while"))

(statement
  (inline_keyword) @_not
  .
  (parenthesized) @string
  (#eq? @_not "not"))

(statement
  (inline_keyword) @_then
  .
  (parenthesized) @string
  (#any-of? @_then "then" "is"))

; `end note`, `end fork`, `fork again`, `split again`.
(statement
  keyword: (keyword) @_keyword
  .
  (identifier) @keyword
  (#eq? @_keyword "end"))

; `left to right direction`, `top to bottom direction`.
(statement
  keyword: (keyword)
  (inline_keyword) @_to
  .
  (identifier) @keyword
  (#eq? @_to "to"))

; Settings.

; `skinparam shadowing false`, `skinparam ArrowColor #333`.
(statement
  keyword: (keyword) @_keyword
  .
  (identifier) @property
  (#any-of? @_keyword "skinparam" "skin" "set"))

(statement
  keyword: (keyword) @_keyword
  .
  (identifier)
  .
  (identifier) @constant
  (#any-of? @_keyword "skinparam" "skin"))

; Lines inside `skinparam { }` and `style` blocks: `ArrowColor #333`.
(statement
  .
  (identifier) @property
  .
  [
    (color)
    (number)
  ])

; Preprocessor.

; Preprocessor variables: `$name`, wherever they appear.
((identifier) @variable.special
  (#match? @variable.special "^\\$"))

((directive_name) @variable.special
  (#match? @variable.special "^!\\$"))

; `!procedure $box($name)`, `!function $double($a)`.
(directive
  name: (directive_name) @_directive
  .
  (identifier) @function
  (#any-of? @_directive "!procedure" "!function" "!unquoted" "!definelong"))

; Calls: `$box("Bob")`.
(statement
  (identifier) @function
  .
  (parenthesized)
  (#match? @function "^\\$"))

(directive
  (identifier) @function
  .
  (parenthesized)
  (#match? @function "^\\$"))

; `!define NAME value`.
(directive
  name: (directive_name) @_directive
  .
  (identifier) @constant
  (#eq? @_directive "!define"))

; Built-in functions: `%getenv("USER")`, `%date()`.
(_
  (symbol) @_percent
  .
  (identifier) @function.builtin
  (#eq? @_percent "%"))

; Constants.

((identifier) @constant
  (#any-of? @constant "true" "false" "TRUE" "FALSE"))
