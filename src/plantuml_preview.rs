use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use lathe_extension_api::{ImageFormat, SurfaceEvent, TextStyle, Tone, ViewBuilder};
use serde::Deserialize;
use zed_extension_api::{self as zed, http_client};

const FILE_SUFFIXES: &[&str] = &[".puml", ".plantuml", ".pu", ".iuml", ".wsd"];

/// What plantuml exits with for a file with no `@start...` block, such as a
/// style file meant for `!include`.
const NO_DIAGRAM_EXIT_CODE: i32 = 100;

/// Lathe refuses a view whose images add up to more than this.
const MAX_VIEW_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// The `"extension_settings": { "plantuml-preview": { ... } }` section.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    /// A plantuml.jar to run with `java -jar`, instead of the `plantuml`
    /// command.
    jar: Option<String>,
    /// A PlantUML server, such as "https://www.plantuml.com/plantuml". When
    /// set, diagrams are sent there instead of rendered on this machine.
    server: Option<String>,
    /// Draw diagrams with PlantUML's dark colors. Local rendering only.
    dark_mode: DarkMode,
}

/// `true`, `false`, or `"auto"` (the default): dark unless the diagram picks
/// its own colors. PlantUML's dark mode only changes its default colors, so a
/// diagram that sets a light fill would get light text on it.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(untagged)]
enum DarkMode {
    Always(bool),
    #[default]
    #[serde(deserialize_with = "auto")]
    Auto,
}

fn auto<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    let value = String::deserialize(deserializer)?;
    if value == "auto" {
        Ok(())
    } else {
        Err(serde::de::Error::custom(format!(
            "expected true, false or \"auto\", found {value:?}"
        )))
    }
}

impl DarkMode {
    fn applies_to(self, text: &str) -> bool {
        match self {
            DarkMode::Always(on) => on,
            DarkMode::Auto => !sets_own_colors(text),
        }
    }
}

/// Whether a diagram styles itself: skinparams, a theme, a `<style>` block,
/// an include (which usually brings styles), or a fill color on an element
/// (`participant Bob #LightBlue`), an activity or a swimlane. Arrow colors
/// (`-[#red]->`), messages and comments don't count.
fn sets_own_colors(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start();
        if line.starts_with('\'') {
            return false;
        }
        let lower = line.to_ascii_lowercase();
        if ["skinparam", "!theme", "<style>", "!include", "skin "]
            .iter()
            .any(|prefix| lower.starts_with(prefix))
        {
            return true;
        }
        // `#pink:Do the thing;` fills an activity. A `#` alone at the start
        // is a protected class member instead.
        if let Some(rest) = line.strip_prefix('#')
            && let Some((color, _)) = rest.split_once(':')
            && line.trim_end().ends_with(';')
            && !color.is_empty()
            && color
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
        {
            return true;
        }
        // Text after a `:` is a message or a label, not a fill.
        let before_text = line.split_once(':').map_or(line, |(before, _)| before);
        let bytes = before_text.as_bytes();
        bytes.iter().enumerate().any(|(index, &byte)| {
            byte == b'#'
                && index > 0
                // After a space it fills an element; after `|` a swimlane.
                && (bytes[index - 1].is_ascii_whitespace() || bytes[index - 1] == b'|')
                && bytes
                    .get(index + 1)
                    .is_some_and(|next| next.is_ascii_alphanumeric())
        })
    })
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            jar: None,
            server: None,
            dark_mode: DarkMode::Auto,
        }
    }
}

impl Settings {
    fn load() -> Result<Self, String> {
        match lathe_extension_api::extension_settings_json()? {
            None => Ok(Self::default()),
            Some(json) => serde_json::from_str(&json)
                .map_err(|error| format!("Couldn't read the plantuml-preview settings: {error}")),
        }
    }
}

/// What a preview last drew.
#[derive(Debug, Clone, Default, PartialEq)]
struct Rendered {
    diagrams: Vec<Vec<u8>>,
    /// PlantUML's error, when it couldn't draw everything. Diagrams can still
    /// be present: PlantUML draws syntax errors as an image.
    problem: Option<Problem>,
}

#[derive(Debug, Clone, PartialEq)]
enum Problem {
    /// The source has an error, which PlantUML usually also drew.
    Syntax(String),
    /// Nothing could render it: plantuml isn't installed, the server is
    /// unreachable, and so on.
    Setup(String),
}

#[derive(Default)]
struct Preview {
    last: Option<Rendered>,
}

#[derive(Default)]
struct State {
    previews: HashMap<String, Preview>,
}

fn render_preview(state: &mut State, view_id: &str) -> lathe_extension_api::Result<()> {
    let preview = state.previews.entry(view_id.to_string()).or_default();
    let Some(buffer) = lathe_extension_api::active_buffer()? else {
        return Ok(());
    };
    // Keep the last diagram up while the new one renders: PlantUML takes a
    // second or two to start.
    draw(view_id, preview.last.as_ref(), true)?;

    let source_dir = buffer
        .abs_path
        .as_deref()
        .and_then(|path| Path::new(path).parent())
        .map(Path::to_path_buf);
    let file_name = buffer
        .abs_path
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "the diagram".to_string());
    let rendered = match Settings::load() {
        Ok(settings) => render(
            &settings,
            view_id,
            &buffer.text,
            source_dir.as_deref(),
            &file_name,
        ),
        Err(error) => Rendered {
            diagrams: Vec::new(),
            problem: Some(Problem::Setup(error)),
        },
    };
    draw(view_id, Some(&rendered), false)?;
    preview.last = Some(rendered);
    Ok(())
}

fn render(
    settings: &Settings,
    view_id: &str,
    text: &str,
    source_dir: Option<&Path>,
    file_name: &str,
) -> Rendered {
    let result = match settings.server.as_deref() {
        Some(server) => render_on_server(server, text),
        None => render_locally(settings, view_id, text, source_dir, file_name),
    };
    result.unwrap_or_else(|error| Rendered {
        diagrams: Vec::new(),
        problem: Some(Problem::Setup(error)),
    })
}

/// The extension's own folder for one preview's files. Previews render from
/// a copy of the editor's text, so unsaved edits show.
fn scratch_dir(view_id: &str) -> Result<PathBuf, String> {
    let name = view_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    let work_dir = std::env::current_dir()
        .map_err(|error| format!("Couldn't find the extension's folder: {error}"))?;
    Ok(work_dir.join("previews").join(name))
}

fn render_locally(
    settings: &Settings,
    view_id: &str,
    text: &str,
    source_dir: Option<&Path>,
    file_name: &str,
) -> Result<Rendered, String> {
    let dir = scratch_dir(view_id)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|error| format!("Couldn't clear {dir:?}: {error}"))?;
    }
    fs::create_dir_all(&dir).map_err(|error| format!("Couldn't create {dir:?}: {error}"))?;
    let input = dir.join("diagram.puml");
    fs::write(&input, text).map_err(|error| format!("Couldn't write {input:?}: {error}"))?;

    let input_arg = input.to_string_lossy().into_owned();
    let output_arg = dir.to_string_lossy().into_owned();
    let dark_mode = settings.dark_mode.applies_to(text).then_some("-darkmode");
    let plantuml_args = dark_mode.into_iter().chain([
        "-tsvg",
        "-charset",
        "UTF-8",
        "-nometadata",
        "-o",
        output_arg.as_str(),
        input_arg.as_str(),
    ]);
    let (program, args) = match settings.jar.as_deref() {
        Some(jar) => (
            "java",
            ["-jar", jar]
                .into_iter()
                .chain(plantuml_args)
                .map(str::to_string)
                .collect::<Vec<_>>(),
        ),
        None => ("plantuml", plantuml_args.map(str::to_string).collect()),
    };

    // The copy lives in the extension's folder, so `!include` paths relative
    // to the real file are found through PlantUML's include path instead.
    // Headless keeps Java from putting an icon in the Dock on macOS.
    let mut java_options = vec!["-Djava.awt.headless=true".to_string()];
    if let Some(source_dir) = source_dir {
        java_options.push(format!(
            "-Dplantuml.include.path={}",
            source_dir.to_string_lossy()
        ));
    }
    let output = zed::process::Command::new(program)
        .args(args)
        .env("JAVA_TOOL_OPTIONS", java_options.join(" "))
        .output()
        .map_err(|error| not_found_help(program, settings, &error))?;

    let diagrams = read_diagrams(&dir)?;
    if output.status == Some(NO_DIAGRAM_EXIT_CODE) && diagrams.is_empty() {
        return Ok(Rendered::default());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let problem = (output.status != Some(0)).then(|| {
        // Errors name the copy; the user knows the file by its own name.
        let message = plantuml_message(&stderr).replace(&input_arg, file_name);
        if diagrams.is_empty() {
            Problem::Setup(message)
        } else {
            Problem::Syntax(message)
        }
    });
    Ok(Rendered { diagrams, problem })
}

fn not_found_help(program: &str, settings: &Settings, error: &str) -> String {
    match settings.jar {
        Some(_) => format!("Couldn't run java: {error}"),
        None => format!(
            "Couldn't run {program}: {error}\n\nInstall PlantUML (`brew install plantuml` on \
             macOS, `apt install plantuml` on Debian and Ubuntu), or point the `jar` setting at \
             a plantuml.jar."
        ),
    }
}

/// PlantUML's stderr, without the line every JVM prints when it picks up
/// `JAVA_TOOL_OPTIONS`.
fn plantuml_message(stderr: &str) -> String {
    let message = stderr
        .lines()
        .filter(|line| !line.starts_with("Picked up JAVA_TOOL_OPTIONS"))
        .collect::<Vec<_>>()
        .join("\n");
    let message = message.trim();
    if message.is_empty() {
        "PlantUML reported an error.".to_string()
    } else {
        message.to_string()
    }
}

/// PlantUML writes `diagram.svg` for the first `@start...` block and
/// `diagram_001.svg` and so on for later ones, which sort in that order.
fn read_diagrams(dir: &Path) -> Result<Vec<Vec<u8>>, String> {
    let mut paths = fs::read_dir(dir)
        .map_err(|error| format!("Couldn't read {dir:?}: {error}"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .collect::<Vec<_>>();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            fs::read(path)
                .map(|svg| paint_background(&svg))
                .map_err(|error| format!("Couldn't read {path:?}: {error}"))
        })
        .collect()
}

/// PlantUML gives its SVGs a background only as CSS on the root element
/// (`style="...background:#FFFFFF;"`), which browsers honor and Lathe's SVG
/// renderer doesn't. Left transparent, a light diagram's dark lines and
/// labels vanish on a dark theme. This paints that color as a rectangle
/// under everything else.
fn paint_background(svg: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(svg);
    let Some(root_start) = text.find("<svg") else {
        return svg.to_vec();
    };
    let Some(root_len) = text[root_start..].find('>') else {
        return svg.to_vec();
    };
    let root_end = root_start + root_len + 1;
    let root = &text[root_start..root_end];
    let Some(color) = css_background(root) else {
        return svg.to_vec();
    };
    let (width, height) = attribute(root, "viewBox")
        .and_then(|view_box| {
            let mut numbers = view_box.split_whitespace().skip(2);
            Some((numbers.next()?.to_string(), numbers.next()?.to_string()))
        })
        .unwrap_or_else(|| ("100%".to_string(), "100%".to_string()));
    let rect = format!(r#"<rect x="0" y="0" width="{width}" height="{height}" fill="{color}"/>"#);
    let mut painted = String::with_capacity(text.len() + rect.len());
    painted.push_str(&text[..root_end]);
    painted.push_str(&rect);
    painted.push_str(&text[root_end..]);
    painted.into_bytes()
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = tag[start..].find('"')?;
    Some(&tag[start..start + len])
}

/// The root's CSS background color, if it's one worth painting: a plain
/// `#hex` color.
fn css_background(root: &str) -> Option<&str> {
    let style = attribute(root, "style")?;
    let color = style
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .find(|(property, _)| property.trim() == "background")?
        .1
        .trim();
    let is_hex = color.len() > 1
        && color.starts_with('#')
        && color[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit());
    is_hex.then_some(color)
}

fn render_on_server(server: &str, text: &str) -> Result<Rendered, String> {
    let url = format!("{}/svg", server.trim_end_matches('/'));
    let response = http_client::HttpRequest::builder()
        .method(http_client::HttpMethod::Post)
        .url(&url)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(text.as_bytes().to_vec())
        .redirect_policy(http_client::RedirectPolicy::FollowLimit(3))
        .build()?
        .fetch()
        .map_err(|error| format!("Couldn't reach {url}: {error}"))?;
    if !looks_like_svg(&response.body) {
        return Err(format!("{url} didn't answer with an SVG image."));
    }
    // The server draws syntax errors as an image too, and says so in a
    // header.
    let problem = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("x-plantuml-diagram-error"))
        .map(|(_, message)| Problem::Syntax(message.clone()));
    Ok(Rendered {
        diagrams: vec![paint_background(&response.body)],
        problem,
    })
}

fn looks_like_svg(body: &[u8]) -> bool {
    let start = &body[..body.len().min(512)];
    String::from_utf8_lossy(start).contains("<svg")
}

fn draw(
    view_id: &str,
    rendered: Option<&Rendered>,
    rendering: bool,
) -> lathe_extension_api::Result<()> {
    let mut view = ViewBuilder::column();
    view.nested(true, |header| {
        match rendered {
            Some(Rendered {
                problem: Some(Problem::Syntax(_)),
                ..
            }) => {
                header.badge("Syntax error", Tone::Error);
            }
            Some(Rendered {
                problem: Some(Problem::Setup(_)),
                ..
            }) => {
                header.badge("Can't render", Tone::Error);
            }
            Some(Rendered { diagrams, .. }) if diagrams.len() > 1 => {
                header.text(&format!("{} diagrams", diagrams.len()), TextStyle::Muted);
            }
            _ => {}
        }
        header.spacer();
        if rendering {
            header.progress(None, Some("Rendering"));
        }
    });

    let Some(rendered) = rendered else {
        return lathe_extension_api::update_view(view_id, &view.build());
    };
    match &rendered.problem {
        Some(Problem::Setup(message)) => {
            view.markdown(message);
        }
        Some(Problem::Syntax(message)) => {
            view.toned_text(message, TextStyle::Code, Tone::Error);
        }
        None => {}
    }
    let total = rendered.diagrams.iter().map(Vec::len).sum::<usize>();
    if total > MAX_VIEW_IMAGE_BYTES {
        view.toned_text(
            &format!(
                "These diagrams come to {:.1} MB, more than the 8 MB a preview can show.",
                total as f64 / (1024.0 * 1024.0)
            ),
            TextStyle::Body,
            Tone::Warning,
        );
        return lathe_extension_api::update_view(view_id, &view.build());
    }
    if rendered.diagrams.is_empty() && rendered.problem.is_none() {
        view.text(
            "No diagram here. Diagrams go between @startuml and @enduml.",
            TextStyle::Muted,
        );
        return lathe_extension_api::update_view(view_id, &view.build());
    }
    let count = rendered.diagrams.len();
    view.scrolling(|scroll| {
        for (index, diagram) in rendered.diagrams.iter().enumerate() {
            if index > 0 {
                scroll.divider();
            }
            let alt = if count > 1 {
                format!("PlantUML diagram {} of {count}", index + 1)
            } else {
                "PlantUML diagram".to_string()
            };
            scroll.image(diagram.clone(), ImageFormat::Svg, Some(&alt));
        }
    });
    lathe_extension_api::update_view(view_id, &view.build())
}

struct PlantUmlPreview;

impl zed::Extension for PlantUmlPreview {
    fn new() -> Self {
        let state = Rc::new(RefCell::new(State::default()));
        lathe_extension_api::register_preview("diagram", "PlantUML Preview", FILE_SUFFIXES)
            .expect("registering the PlantUML preview");

        lathe_extension_api::on_surface_event(move |event| {
            let mut state = state.borrow_mut();
            match event {
                SurfaceEvent::PreviewOpened(file) => render_preview(&mut state, &file.view_id),
                SurfaceEvent::PreviewChanged(view_id) => render_preview(&mut state, view_id),
                SurfaceEvent::PreviewClosed(view_id) => {
                    state.previews.remove(view_id);
                    if let Ok(dir) = scratch_dir(view_id)
                        && dir.exists()
                    {
                        fs::remove_dir_all(&dir)
                            .map_err(|error| format!("Couldn't remove {dir:?}: {error}"))?;
                    }
                    Ok(())
                }
                _ => Ok(()),
            }
        });

        PlantUmlPreview
    }
}

zed::register_extension!(PlantUmlPreview);

#[cfg(test)]
mod tests;
