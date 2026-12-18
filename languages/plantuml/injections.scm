; `@startjson` and `@startyaml` bodies are colored as JSON and YAML.

((raw_diagram
  kind: (keyword) @_kind
  body: (raw_body) @injection.content)
  (#eq? @_kind "@startjson")
  (#set! injection.language "json"))

((raw_diagram
  kind: (keyword) @_kind
  body: (raw_body) @injection.content)
  (#eq? @_kind "@startyaml")
  (#set! injection.language "yaml"))
