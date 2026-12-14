use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use std::io::{self, stdout};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

const LOGO: &str = r#"
    █████╗ ███████╗██████╗ ██╗██████╗ ███████╗
   ██╔══██╗██╔════╝██╔══██╗██║██╔══██╗██╔════╝
   ███████║███████╗██████╔╝██║██████╔╝█████╗  
   ██╔══██║╚════██║██╔═══╝ ██║██╔══██╗██╔══╝  
   ██║  ██║███████║██║     ██║██║  ██║███████╗
   ╚═╝  ╚═╝╚══════╝╚═╝     ╚═╝╚═╝  ╚═╝╚══════╝
"#;

const TAGLINE: &str = "dotfiles · mangowm · aspire";
const BATTERY_LIMIT: &str = "Límite de carga de batería";
const CAMERA: &str = "Cámara (bloquear)";

const ITEMS: &[&str] = &[
    "Apps",
    "Settings",
    BATTERY_LIMIT,
    CAMERA,
    "Style",
    "Utils",
    "System",
    "Extras",
];

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;

    let mut state = ListState::default();
    state.select(Some(0));
    let mut status = String::new();

    loop {
        terminal.draw(|f| {
            let area = f.area();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(8),
                    Constraint::Length(2),
                    Constraint::Min(6),
                    Constraint::Length(2),
                ])
                .split(area);

            // Logo
            let logo = Paragraph::new(LOGO)
                .alignment(Alignment::Center)
                .style(Style::default().add_modifier(Modifier::BOLD));
            f.render_widget(logo, chunks[0]);

            // Tagline
            let tag = Paragraph::new(TAGLINE)
                .alignment(Alignment::Center)
                .style(Style::default());
            f.render_widget(tag, chunks[1]);

            // Menu
            let items: Vec<ListItem> = ITEMS
                .iter()
                .map(|s| ListItem::new(format!("  {s}")))
                .collect();
            let list = List::new(items)
                .block(Block::default().borders(Borders::NONE))
                .highlight_style(Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD))
                .highlight_symbol("▸ ");
            f.render_stateful_widget(list, chunks[2], &mut state);

            // Footer
            let footer = Paragraph::new(if status.is_empty() {
                "↑/↓ navegar · Enter abrir · q salir"
            } else {
                &status
            })
            .alignment(Alignment::Center)
            .style(Style::default());
            f.render_widget(footer, chunks[3]);
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Up => {
                            let i = state.selected().unwrap_or(0);
                            state.select(Some(if i == 0 { ITEMS.len() - 1 } else { i - 1 }));
                        }
                        KeyCode::Down => {
                            let i = state.selected().unwrap_or(0);
                            state.select(Some((i + 1) % ITEMS.len()));
                        }
                        KeyCode::Enter => {
                            let selected = state.selected().map(|index| ITEMS[index]);
                            status = match selected {
                                Some(BATTERY_LIMIT) => {
                                    applet("battery-limit.sh", "Límite de carga")
                                }
                                Some(CAMERA) => applet("camera.sh", "Cámara"),
                                _ => status,
                            };
                        }
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        _ => {}
                    }
                }
            }
        }
    }

    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;
    Ok(())
}

fn applet(script: &str, label: &str) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let Some(home) = home else {
        return format!("{label}: no se encuentra el directorio personal");
    };
    let path = home.join(".dots/scripts/rofi/applets").join(script);
    match Command::new("bash")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => String::new(),
        Ok(_) => format!("{label}: el selector terminó con un error"),
        Err(error) => format!("{label}: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn dump_frame() {
        let backend = TestBackend::new(90, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                let area = f.area();
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(8),
                        Constraint::Length(2),
                        Constraint::Min(6),
                        Constraint::Length(2),
                    ])
                    .split(area);
                let logo = Paragraph::new(LOGO)
                    .alignment(Alignment::Center)
                    .style(Style::default().add_modifier(Modifier::BOLD));
                f.render_widget(logo, chunks[0]);
                let tag = Paragraph::new(TAGLINE)
                    .alignment(Alignment::Center)
                    .style(Style::default());
                f.render_widget(tag, chunks[1]);
                let items: Vec<ListItem> = ITEMS
                    .iter()
                    .map(|s| ListItem::new(format!("  {s}")))
                    .collect();
                let mut st = ListState::default();
                st.select(Some(0));
                let list = List::new(items)
                    .highlight_style(
                        Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
                    )
                    .highlight_symbol("▸ ");
                f.render_stateful_widget(list, chunks[2], &mut st);
                let footer = Paragraph::new("↑/↓ navigate · Enter select · q quit")
                    .alignment(Alignment::Center)
                    .style(Style::default());
                f.render_widget(footer, chunks[3]);
            })
            .unwrap();
        println!("{}", terminal.backend().to_string());
    }
}
