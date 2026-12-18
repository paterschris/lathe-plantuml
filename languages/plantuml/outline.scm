; Named diagrams, and what each declares: `class Foo`, `actor User`,
; `participant "Auth Server"`. Control lines (`alt`, `if`, `loop`) aren't
; declarations, so they stay out.

(diagram_start
  kind: (keyword) @context
  name: (rest_of_line) @name) @item

(statement
  keyword: (keyword) @context
  .
  [
    (identifier)
    (string)
    (parenthesized)
  ] @name
  (#any-of? @context
    "abstract" "actor" "agent" "annotation" "archimate" "artifact" "boundary"
    "card" "circle" "class" "cloud" "collections" "component" "control"
    "database" "diamond" "entity" "enum" "exception" "file" "folder" "frame"
    "hexagon" "interface" "json" "label" "map" "metaclass" "namespace" "node"
    "object" "package" "participant" "partition" "person" "port" "portin"
    "portout" "protocol" "queue"
    "rectangle" "record" "stack" "state" "storage" "struct" "usecase")) @item
