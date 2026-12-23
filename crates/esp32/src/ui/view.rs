// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use ratatui::{
    layout::{
        Constraint::{Length, Min, Percentage},
        Layout, Rect,
    },
    style::{Color, Style, Stylize},
    text::Line,
    widgets::{Block, BorderType, Clear, Gauge, List, ListState, Paragraph, Wrap},
    Frame,
};

use super::{App, Input, Panel, Update};

const MINT: Color = Color::Rgb(112, 225, 187);
const DIM: Color = Color::Rgb(135, 159, 181);
const INK: Color = Color::Rgb(19, 38, 53);

fn block(title: &str, active: bool) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .title(format!(" {title} "))
        .fg(if active { MINT } else { DIM })
}

fn list(
    frame: &mut Frame,
    rect: Rect,
    panel: Block,
    rows: Vec<String>,
    selected: usize,
    active: bool,
) {
    let style = if active {
        Style::new().bg(MINT).fg(INK).bold()
    } else {
        Style::new().bg(INK).fg(MINT)
    };
    let widget = List::new(rows)
        .block(panel)
        .highlight_symbol("› ")
        .highlight_style(style);
    frame.render_stateful_widget(
        widget,
        rect,
        &mut ListState::default().with_selected(Some(selected)),
    );
}

pub(super) fn fits(area: Rect) -> bool {
    area.width >= 72 && area.height >= 23
}

impl App {
    pub(super) fn draw(&self, frame: &mut Frame) {
        let area = frame.area();
        if !fits(area) {
            frame.render_widget(
                Paragraph::new("Enlarge the terminal to 72 × 23 or more.").yellow(),
                area,
            );
            return;
        }
        let [title, body, ports, status, hints] =
            Layout::vertical([Length(2), Min(10), Length(5), Length(4), Length(2)]).areas(area);
        let [files, profile] = Layout::horizontal([Percentage(46), Percentage(54)]).areas(body);
        let file = self
            .firmware
            .as_ref()
            .map(|f| f.path.file_name().unwrap().to_string_lossy())
            .unwrap_or("No firmware selected".into());
        let banner = Line::from(vec![
            " ARKSYNC ".bold().fg(INK).bg(MINT),
            "  ESP32   /   ".fg(DIM),
            file.bold(),
        ]);
        frame.render_widget(banner, title);
        let active = self.panel == Panel::Files;
        let dir = &self.browser.dir;
        let name = dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy();
        let rows = self
            .browser
            .entries
            .iter()
            .enumerate()
            .map(|(index, path)| {
                if Some(path.as_path()) == dir.parent() {
                    return "../".into();
                }
                let name = path.file_name().unwrap().to_string_lossy();
                if index < self.browser.first_file {
                    format!("{name}/")
                } else {
                    name.into_owned()
                }
            })
            .collect();
        list(
            frame,
            files,
            block(&format!("1  Files · {name}"), active),
            rows,
            self.browser.index,
            active,
        );

        let active = self.panel == Panel::Profile;
        let panel = block(
            if self.dirty {
                "2  Profile · unsaved"
            } else {
                "2  Profile"
            },
            active,
        );
        if let Some(f) = &self.firmware {
            let rows = self
                .fields()
                .iter()
                .map(|field| {
                    let value = field.value(&f.profile);
                    format!(
                        "{:15}{}",
                        field.name(),
                        if value.is_empty() { "default" } else { &value }
                    )
                })
                .collect();
            let addresses = format!(" Write 0x0 · Boot {:#x} ", f.profile.chip.boot_address());
            list(
                frame,
                profile,
                panel.title_bottom(addresses),
                rows,
                self.field,
                active,
            );
        } else {
            frame.render_widget(Paragraph::new("Select a file to load its settings.\n\nELF   Build or flash\nBIN   Flash merged image")
                .wrap(Wrap::default()).block(panel), profile);
        }
        let active = self.panel == Panel::Ports;
        let panel = block("3  USB serial · select and probe with p", active);
        if self.ports.is_empty() {
            frame.render_widget(
                Paragraph::new("No USB serial ports found. Connect a board or use --port.")
                    .block(panel),
                ports,
            );
        } else {
            list(
                frame,
                ports,
                panel,
                self.ports.iter().map(|port| port.label()).collect(),
                self.port,
                active,
            );
        }
        let instructions = if let Some(percent) = self.progress {
            frame.render_widget(
                Gauge::default()
                    .block(block(&self.status, true))
                    .percent(percent)
                    .gauge_style(Style::new().fg(MINT).bg(INK)),
                status,
            );
            " Do not disconnect the board."
        } else {
            let color = if self.error {
                Color::LightRed
            } else {
                Color::White
            };
            let name = if self.error { "Error" } else { "Status" };
            frame.render_widget(
                Paragraph::new(self.status.as_str())
                    .fg(color)
                    .wrap(Wrap::default())
                    .block(block(name, false)),
                status,
            );
            if self.job.is_some() {
                " Waiting for board…"
            } else {
                " Tab  Switch   ↑↓  Move   Enter  Select/edit   o  Open path   q  Quit\n v  Inspect    b  Build   s  Save   p  Probe   f  Flash   r  Refresh"
            }
        };
        frame.render_widget(Paragraph::new(instructions).fg(MINT), hints);

        if let Some(editor) = &self.editor {
            let (title, hint) = match editor.input {
                Input::Open => (
                    "Open firmware",
                    "Absolute path or relative to the launch directory",
                ),
                Input::Export => (
                    "Save merged BIN",
                    "Enter a new filename. Existing files are protected",
                ),
                Input::Setting(field) => (field.name(), field.hint()),
            };
            let area = Rect::new(2, body.y + 1, area.width - 4, 6);
            let line = Line::from(editor.text.as_str());
            let width = line.width();
            let scroll = (width + 1).saturating_sub(area.width as usize - 4);
            frame.render_widget(Clear, area);
            frame.render_widget(block(title, true), area);
            frame.render_widget(
                Paragraph::new(line).scroll((0, scroll as u16)),
                Rect::new(area.x + 2, area.y + 2, area.width - 4, 1),
            );
            frame.set_cursor_position((area.x + 2 + (width - scroll) as u16, area.y + 2));
            frame.render_widget(
                hint.fg(DIM),
                Rect::new(area.x + 2, area.y + 4, area.width - 4, 1),
            );
            frame.render_widget(Clear, hints);
            frame.render_widget(
                " Enter  Apply     Ctrl-U  Clear     Esc  Cancel".fg(MINT),
                hints,
            );
        }
        if let Some(Update::Confirm {
            board, image, end, ..
        }) = &self.review
        {
            let port = &self.ports[self.port].name;
            let file = self.firmware.as_ref().unwrap().path.display();
            let review = vec![
                Line::from(format!("Port   {port}")).bold(),
                Line::from(board.as_str()).fg(MINT),
                Line::raw(""),
                Line::from(format!("Erase  0x0 – {end:#x} (inclusive)"))
                    .yellow()
                    .bold(),
                Line::from("Replaces the bootloader, partition table and application.").yellow(),
                Line::from("Data in this range, including NVS, will be lost.").yellow(),
                Line::raw(""),
                Line::from(image.as_str()),
                Line::from(format!("File   {file}")),
            ];
            frame.render_widget(Clear, area);
            frame.render_widget(
                Paragraph::new(review)
                    .wrap(Wrap::default())
                    .block(block("Confirm flash", true)),
                Rect::new(area.x, area.y, area.width, area.height - 2),
            );
            frame.render_widget(
                " y  Write to flash       Enter / Esc / n  Cancel"
                    .bold()
                    .fg(MINT),
                hints,
            );
        }
    }
}
