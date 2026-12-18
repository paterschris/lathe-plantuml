use super::*;

#[test]
fn test_settings_parse_and_reject_typos() {
    let settings: Settings =
        serde_json::from_str(r#"{ "server": "https://www.plantuml.com/plantuml" }"#).unwrap();
    assert_eq!(
        settings,
        Settings {
            jar: None,
            server: Some("https://www.plantuml.com/plantuml".into()),
            dark_mode: DarkMode::Auto,
        }
    );
    for (json, expected) in [
        (r#"{ "dark_mode": false }"#, DarkMode::Always(false)),
        (r#"{ "dark_mode": true }"#, DarkMode::Always(true)),
        (r#"{ "dark_mode": "auto" }"#, DarkMode::Auto),
    ] {
        let settings: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(settings.dark_mode, expected, "{json}");
    }
    assert!(serde_json::from_str::<Settings>(r#"{ "dark_mode": "sometimes" }"#).is_err());
    assert!(
        serde_json::from_str::<Settings>(r#"{ "sever": "x" }"#).is_err(),
        "a misspelled setting is reported rather than ignored"
    );
}

#[test]
fn test_plantuml_message_drops_the_jvm_notice() {
    let stderr = "Picked up JAVA_TOOL_OPTIONS: -Djava.awt.headless=true\n\
                  Error line 3 in file: diagram.puml\n\
                  Some diagram description contains errors\n";
    assert_eq!(
        plantuml_message(stderr),
        "Error line 3 in file: diagram.puml\nSome diagram description contains errors"
    );
    assert_eq!(
        plantuml_message("Picked up JAVA_TOOL_OPTIONS: -Dx=y\n"),
        "PlantUML reported an error."
    );
}

#[test]
fn test_looks_like_svg() {
    assert!(looks_like_svg(
        br#"<?xml version="1.0" encoding="us-ascii" standalone="no"?><svg xmlns="http://www.w3.org/2000/svg">"#
    ));
    assert!(!looks_like_svg(
        b"<!DOCTYPE html><html><body>Not found</body></html>"
    ));
    assert!(!looks_like_svg(b""));
}

#[test]
fn test_diagrams_are_read_in_document_order() {
    let dir = std::env::temp_dir().join(format!("plantuml-preview-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (name, contents) in [
        ("diagram_002.svg", "third"),
        ("diagram.svg", "first"),
        ("diagram_001.svg", "second"),
        ("diagram.puml", "source"),
    ] {
        fs::write(dir.join(name), contents).unwrap();
    }
    let diagrams = read_diagrams(&dir).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        diagrams,
        vec![b"first".to_vec(), b"second".to_vec(), b"third".to_vec()]
    );
}

#[test]
fn test_scratch_dirs_are_safe_names() {
    let dir = scratch_dir("preview/../../etc:1").unwrap();
    assert_eq!(
        dir.file_name().and_then(|name| name.to_str()),
        Some("preview_______etc_1")
    );
    assert!(dir.ends_with(Path::new("previews").join("preview_______etc_1")));
}

#[test]
fn test_background_is_painted_under_the_diagram() {
    let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" style="width:563px;height:489px;background:#FFFFFF;" width="563px" height="489px" viewBox="0 0 563 489"><g><path stroke="#181818"/></g></svg>"##;
    let painted = String::from_utf8(paint_background(svg)).unwrap();
    assert!(
        painted.contains(
            r##"viewBox="0 0 563 489"><rect x="0" y="0" width="563" height="489" fill="#FFFFFF"/><g>"##
        ),
        "the rectangle is the root's first child, so it's under everything: {painted}"
    );
}

#[test]
fn test_background_is_left_alone_when_there_is_none_to_paint() {
    let transparent = br#"<svg xmlns="http://www.w3.org/2000/svg" style="background:transparent;" viewBox="0 0 10 10"></svg>"#;
    assert_eq!(paint_background(transparent), transparent.to_vec());
    let unstyled = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"></svg>"#;
    assert_eq!(paint_background(unstyled), unstyled.to_vec());
    assert_eq!(paint_background(b"not an svg"), b"not an svg".to_vec());
}

#[test]
fn test_background_without_a_view_box_fills_the_image() {
    let svg = br##"<svg style="background:#1B1B1B" width="20px"></svg>"##;
    let painted = String::from_utf8(paint_background(svg)).unwrap();
    assert!(painted.contains(r##"<rect x="0" y="0" width="100%" height="100%" fill="#1B1B1B"/>"##));
}

#[test]
fn test_auto_dark_mode_leaves_styled_diagrams_light() {
    let plain = "@startuml\nAlice -[#red]-> Bob : hi #1\n' skinparam in a comment\n@enduml\n";
    assert!(DarkMode::Auto.applies_to(plain));
    for styled in [
        "@startuml\n!include shared/style.iuml\nA -> B\n@enduml",
        "@startuml\n  skinparam backgroundColor #EEE\n@enduml",
        "@startuml\n!theme cerulean\n@enduml",
        "@startuml\n<style>\n</style>\n@enduml",
        "@startuml\nparticipant Bob #LightBlue\n@enduml",
        "@startuml\nstart\n#pink:Do it;\n@enduml",
        "@startuml\n|#AntiqueWhite|Lane|\n@enduml",
    ] {
        assert!(!DarkMode::Auto.applies_to(styled), "{styled}");
    }
    assert!(
        DarkMode::Auto.applies_to("@startuml\nclass Foo {\n  #size: int\n}\n@enduml"),
        "a protected member isn't a color"
    );
    assert!(DarkMode::Always(true).applies_to("skinparam x y"));
    assert!(!DarkMode::Always(false).applies_to(plain));
}
