// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{
    env, fs,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};

use eyre::{ensure, eyre, Result};
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
        KeyModifiers,
    },
    execute,
};

use crate::{
    device::{self, Port, Update},
    image::Firmware,
    profile::Profile,
};

mod form;
mod view;
use form::Field;

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Files,
    Profile,
    Ports,
}

#[derive(Clone, Copy)]
enum Input {
    Open,
    Export,
    Setting(Field),
}

struct Editor {
    input: Input,
    text: String,
}

struct Browser {
    dir: PathBuf,
    entries: Vec<PathBuf>,
    first_file: usize,
    index: usize,
}

impl Browser {
    fn open(dir: &Path) -> Result<Self> {
        let dir = dir.canonicalize()?;
        let mut entries = Vec::new();
        let mut files = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                entries.push(path);
            } else if Firmware::candidate(&path) {
                files.push(path);
            }
        }
        entries.sort();
        files.sort();
        if let Some(parent) = dir.parent() {
            entries.insert(0, parent.to_path_buf());
        }
        let first_file = entries.len();
        let index = if files.is_empty() { 0 } else { first_file };
        entries.extend(files);
        Ok(Self {
            dir,
            entries,
            first_file,
            index,
        })
    }

    fn highlight(&mut self, file: &Path) {
        if let Some(index) = self.entries.iter().position(|p| p == file) {
            self.index = index;
        }
    }
}

struct App {
    browser: Browser,
    firmware: Option<Firmware>,
    field: usize,
    panel: Panel,
    manual_port: Option<String>,
    ports: Vec<Port>,
    port: usize,
    editor: Option<Editor>,
    job: Option<Receiver<Update>>,
    review: Option<Update>,
    progress: Option<u16>,
    status: String,
    error: bool,
    dirty: bool,
}

impl App {
    fn new(file: Option<PathBuf>, manual_port: Option<String>) -> Result<Self> {
        let default = Path::new("target/firmware");
        let dir = if default.is_dir() {
            default
        } else {
            Path::new(".")
        };
        let mut app = Self {
            browser: Browser::open(dir)?,
            firmware: None,
            field: 0,
            panel: Panel::Files,
            manual_port,
            ports: vec![],
            port: 0,
            editor: None,
            job: None,
            review: None,
            progress: None,
            status: "Open an ELF or merged BIN. Image preparation works offline.".into(),
            error: false,
            dirty: false,
        };
        if let Some(file) = file {
            app.select(env::current_dir()?.join(file))?;
        }
        app.refresh_ports();
        Ok(app)
    }

    fn set_status(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.error = false;
    }

    fn fail(&mut self, e: eyre::Report) {
        self.status = format!("{e:#}");
        self.error = true;
    }

    fn select(&mut self, file: PathBuf) -> Result<()> {
        let firmware = Firmware::open(file)?;
        let mut browser = Browser::open(firmware.path.parent().unwrap())?;
        browser.highlight(&firmware.path);
        let config = Profile::path(&firmware.path);
        self.set_status(if config.exists() {
            format!("Loaded {}", config.display())
        } else {
            "Plant Knot defaults. Edit values with Enter, then press s to save beside the firmware."
                .into()
        });
        self.browser = browser;
        self.firmware = Some(firmware);
        self.panel = Panel::Profile;
        self.dirty = false;
        self.field = 0;
        Ok(())
    }

    fn refresh_ports(&mut self) {
        match device::ports(self.manual_port.as_deref()) {
            Ok(ports) => {
                self.port = self
                    .ports
                    .get(self.port)
                    .and_then(|current| ports.iter().position(|p| p == current))
                    .unwrap_or_default();
                self.ports = ports;
            }
            Err(e) => {
                self.ports.clear();
                self.port = 0;
                self.fail(e);
            }
        }
    }

    fn firmware(&self) -> Result<&Firmware> {
        self.firmware
            .as_ref()
            .ok_or_else(|| eyre!("Open an ELF or merged BIN first"))
    }

    fn fields(&self) -> &'static [Field] {
        self.firmware.as_ref().map_or(&[], |f| Field::all(f.elf))
    }

    fn enter(&mut self) -> Result<()> {
        match self.panel {
            Panel::Ports => self.start_job(false)?,
            Panel::Files => {
                if let Some(path) = self.browser.entries.get(self.browser.index) {
                    if self.browser.index < self.browser.first_file {
                        self.browser = Browser::open(path)?;
                    } else {
                        self.select(path.clone())?;
                    }
                }
            }
            Panel::Profile => {
                let profile = &self.firmware()?.profile;
                let field = self.fields()[self.field];
                self.editor = Some(Editor {
                    input: Input::Setting(field),
                    text: field.value(profile),
                });
            }
        }
        Ok(())
    }

    fn submit(&mut self) -> Result<()> {
        let editor = self.editor.as_ref().unwrap();
        let value = editor.text.trim();
        match editor.input {
            Input::Open => self.select(env::current_dir()?.join(value))?,
            Input::Export => {
                ensure!(!value.is_empty(), "Specify a new BIN path");
                let path = self
                    .firmware()?
                    .export(Some(env::current_dir()?.join(value)))?;
                self.browser = Browser::open(path.parent().unwrap())?;
                self.browser.highlight(&path);
                self.set_status(format!("Created {}", path.display()));
            }
            Input::Setting(field) => {
                let f = self.firmware.as_mut().unwrap();
                field.set(&mut f.profile, value)?;
                self.dirty = true;
                self.set_status("Unsaved profile. Press s to keep these settings for this file.");
            }
        }
        self.editor = None;
        Ok(())
    }

    fn start_job(&mut self, flash: bool) -> Result<()> {
        let port = self
            .ports
            .get(self.port)
            .ok_or_else(|| eyre!("Connect a board or specify --port"))?;
        let image = if flash {
            Some(self.firmware()?.prepare()?)
        } else {
            None
        };
        let profile = if flash {
            self.firmware()?.profile.clone()
        } else {
            Profile::default()
        };
        self.job = Some(device::start(port.clone(), profile, image));
        self.set_status(format!("Connecting to {} and detecting chip…", port.name));
        Ok(())
    }

    fn read_updates(&mut self) {
        while let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(review @ Update::Confirm { .. }) => {
                    self.review = Some(review);
                    self.set_status("Review the connected board and the entire erase range.");
                }
                Ok(Update::Progress { label, percent }) => {
                    self.set_status(label);
                    self.progress = Some(percent);
                }
                Ok(Update::Done(result)) => {
                    self.job = None;
                    self.progress = None;
                    match result {
                        Ok(message) => self.set_status(message),
                        Err(e) => self.fail(e),
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    self.progress = None;
                    self.fail(eyre!("Serial worker stopped unexpectedly"));
                }
                Err(TryRecvError::Empty) => break,
            }
        }
    }

    fn key(&mut self, event: KeyEvent) -> Result<bool> {
        use KeyCode::*;
        let key = event.code;
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        let cancel = key == Esc || (ctrl && key == Char('c'));
        if self.job.is_some() {
            if self.review.is_some() && (cancel || matches!(key, Char('y' | 'n') | Enter)) {
                let write = key == Char('y') && event.modifiers.is_empty();
                if let Some(Update::Confirm { answer, .. }) = self.review.take() {
                    let _ = answer.send(write);
                    self.set_status(if write {
                        "Preparing flash…"
                    } else {
                        "Cancelling…"
                    });
                }
            }
            return Ok(false);
        }
        if let Some(edit) = &mut self.editor {
            match key {
                _ if cancel => self.editor = None,
                Enter => self.submit()?,
                Backspace => {
                    edit.text.pop();
                }
                Char('u') if ctrl => edit.text.clear(),
                Char(c) if !ctrl => edit.text.push(c),
                _ => {}
            }
            return Ok(false);
        }
        match key {
            Char('q') => return Ok(true),
            Char('c') if ctrl => return Ok(true),
            Tab => {
                self.panel = match self.panel {
                    Panel::Files => Panel::Profile,
                    Panel::Profile => Panel::Ports,
                    Panel::Ports => Panel::Files,
                }
            }
            Char('1') => self.panel = Panel::Files,
            Char('2') => self.panel = Panel::Profile,
            Char('3') => self.panel = Panel::Ports,
            Up | Down => {
                let count = self.fields().len();
                let (index, len) = match self.panel {
                    Panel::Files => (&mut self.browser.index, self.browser.entries.len()),
                    Panel::Profile => (&mut self.field, count),
                    Panel::Ports => (&mut self.port, self.ports.len()),
                };
                if len > 0 {
                    *index = (*index + if key == Up { len - 1 } else { 1 }) % len;
                }
            }
            Enter => self.enter()?,
            Backspace if self.panel == Panel::Files => {
                if let Some(parent) = self.browser.dir.parent() {
                    self.browser = Browser::open(parent)?;
                }
            }
            Char('o') => {
                self.editor = Some(Editor {
                    input: Input::Open,
                    text: String::new(),
                })
            }
            Char('b') => {
                let f = self.firmware()?;
                ensure!(f.elf, "Select an ELF to build a new image");
                self.editor = Some(Editor {
                    input: Input::Export,
                    text: f.path.with_extension("merged.bin").display().to_string(),
                });
            }
            Char('s') => {
                let f = self.firmware()?;
                f.profile.validate(f.elf)?;
                let saved = f.profile.save(&f.path)?;
                self.dirty = false;
                self.set_status(format!("Saved {}", saved.display()));
            }
            Char('v') => {
                let f = self.firmware()?;
                self.set_status(f.prepare()?.summary(&f.profile));
            }
            Char('p') => self.start_job(false)?,
            Char('f') => self.start_job(true)?,
            Char('r') => {
                self.browser = Browser::open(&self.browser.dir)?;
                self.refresh_ports();
            }
            _ => {}
        }
        Ok(false)
    }

    fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
        let mut last_scan = Instant::now();
        loop {
            self.read_updates();
            if self.job.is_none() && last_scan.elapsed() >= Duration::from_secs(2) {
                self.refresh_ports();
                last_scan = Instant::now();
            }
            let area = terminal.draw(|frame| self.draw(frame))?.area;
            let too_small = !view::fits(area);
            if !event::poll(Duration::from_millis(100))? {
                continue;
            }
            match event::read()? {
                Event::Key(k)
                    if too_small && !matches!(k.code, KeyCode::Esc | KeyCode::Char('q' | 'n')) => {}
                Event::Key(k) if k.kind == KeyEventKind::Press => match self.key(k) {
                    Ok(true) => return Ok(()),
                    Ok(false) => {}
                    Err(e) => self.fail(e),
                },
                Event::Paste(text) => {
                    if let Some(editor) = &mut self.editor {
                        editor.text.push_str(text.trim());
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn run(file: Option<PathBuf>, port: Option<String>) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Open sk-esp32 in a terminal, or use ports, inspect or image"
    );
    let mut app = App::new(file, port)?;
    let mut terminal = ratatui::try_init()?;
    let result = execute!(io::stdout(), EnableBracketedPaste)
        .map_err(Into::into)
        .and_then(|_| app.run(&mut terminal));
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use ratatui::{backend::TestBackend, Terminal};

    use super::*;

    fn render(app: &App, width: u16, height: u16) -> Result<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height))?;
        terminal.draw(|frame| app.draw(frame))?;
        Ok(terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect())
    }

    #[test]
    fn edit_save_and_reload_with_keyboard() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("test.elf");
        fs::write(&file, b"\x7fELF")?;
        let mut app = App::new(Some(file.clone()), None)?;
        assert!(render(&app, 80, 24)?.contains("115200"));
        app.key(KeyCode::Down.into())?;
        app.key(KeyCode::Down.into())?;
        app.key(KeyCode::Enter.into())?;
        app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL))?;
        for c in "460800".chars() {
            app.key(KeyCode::Char(c).into())?;
        }
        app.key(KeyCode::Enter.into())?;
        assert!(app.dirty);
        app.key(KeyCode::Char('s').into())?;
        assert!(!app.dirty);
        app.select(file)?;
        assert_eq!(app.firmware()?.profile.baud, 460800);
        assert!(render(&app, 72, 23)?.contains("460800"));
        Ok(())
    }

    #[test]
    fn review_defaults_to_cancel_and_shows_erase_range() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("plant-knot.bin");
        fs::write(&file, [0xe9; 4])?;
        let mut app = App::new(Some(file), Some("TEST_PORT".into()))?;
        let (tx, rx) = mpsc::channel();
        app.job = Some(rx);
        for key in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char('y')] {
            let (answer, response) = mpsc::channel();
            tx.send(Update::Confirm {
                board: "esp32s3 · 8MB".into(),
                image: "app 0x10000".into(),
                end: 0x35fff,
                answer,
            })
            .unwrap();
            app.read_updates();
            let text = render(&app, 72, 23)?;
            for label in ["TEST_PORT", "0x35fff", "plant-knot.bin", "NVS", "Cancel"] {
                assert!(text.contains(label), "{label}");
            }
            app.key(KeyCode::Char('f').into())?;
            assert!(response.try_recv().is_err());
            app.key(key.into())?;
            assert_eq!(response.try_recv()?, key == KeyCode::Char('y'));
        }
        Ok(())
    }
}
