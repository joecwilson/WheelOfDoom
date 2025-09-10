use clap::Parser;
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{
        palette::{
            tailwind::{GREEN, SLATE},
        },
        Color, Modifier, Style, Stylize,
    },
    symbols::border,
    text::Line,
    widgets::{Block, HighlightSpacing, List, ListItem, Widget},
    DefaultTerminal, Frame,
};

const SELECTED_STYLE: Style = Style::new().bg(SLATE.c800).add_modifier(Modifier::BOLD);
const TEXT_FG_COLOR: Color = SLATE.c200;
const COMPLETED_TEXT_FG_COLOR: Color = GREEN.c500;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Name of file containing everything that is valid
    #[arg(short, long)]
    valid_names: PathBuf,
}

#[derive(serde::Deserialize, Debug, PartialEq)]
struct PeopleRawFormat {
    /// Everyone in section
    all_names: Vec<String>,
    /// People in section who are determined to be misbehaving
    bad_names: Vec<String>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let people = get_people_list(&args.valid_names)?;
    let mut terminal = ratatui::init();
    let app_result = App::new(people).run(&mut terminal);
    ratatui::restore();
    Ok(app_result?)
}

#[derive(Debug)]
pub struct Person {
    name: String,
    is_bad: bool,
    last_called_idx: Option<i32>,
    selected: bool,
}

fn get_people_list(fileath: &Path) -> anyhow::Result<Vec<Person>> {
    let mut f = File::open(fileath)?;
    let mut buf = String::new();
    f.read_to_string(&mut buf)?;
    // No buf reader, because we want to read directly from disk, so that the
    // bad list can be dynamically updated using a standard text editor

    let parsed: PeopleRawFormat = serde_json5::from_str(&buf)?;
    let mut people = Vec::new();

    for person in parsed.all_names {
        // TODO: fix to be more efficent
        let is_bad = parsed.bad_names.contains(&person);
        people.push(Person {
            name: person,
            is_bad: is_bad,
            last_called_idx: Option::None,
            selected: is_bad,
        });
    }

    return Result::Ok(people);
}

#[derive(Debug)]
pub struct App {
    people: Vec<Person>,
    people_called: i32,
    exit: bool,
    wheel_rotations_left: i32,
}

impl App {
    pub fn new(people: Vec<Person>) -> App {
        App {
            people: people,
            exit: false,
            people_called: 0,
            wheel_rotations_left: 0,
        }
    }

    /// runs the application's main loop until the user quits
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.exit {
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_events()?;
        }
        Ok(())
    }

    fn draw(&self, frame: &mut Frame) {
        frame.render_widget(self, frame.area());
    }

    fn handle_events(&mut self) -> io::Result<()> {
        match event::read()? {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event)
            }
            _ => {}
        };
        Result::Ok(())
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) {
        match key_event.code {
            KeyCode::Char('q') => self.exit(),
            KeyCode::Enter => self.spin_wheel(),
            _ => {}
        }
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    fn spin_wheel(&mut self) {
        // Called when the wheel needs to spin

        // Select a person
        todo!()
    }
}

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer)
    where
        Self: Sized,
    {
        let title = Line::from(" List of DOOM :) ".bold());
        let instructions = Line::from(vec![
            " Spin ".into(),
            "<Enter>".blue().bold(),
            " Quit ".into(),
            "<Q> ".blue().bold(),
        ]);
        let block = Block::bordered()
            .title(title.centered())
            .title_bottom(instructions.centered())
            .border_set(border::THICK);

        let items: Vec<ListItem> = self
            .people
            .iter()
            .enumerate()
            .map(|(i, person)| ListItem::from(person))
            .collect();

        let list = List::new(items)
            .block(block)
            .highlight_style(SELECTED_STYLE)
            .highlight_symbol(">")
            .highlight_spacing(HighlightSpacing::Always);
        Widget::render(list, area, buf);
    }
}

impl From<&Person> for ListItem<'_> {
    fn from(value: &Person) -> Self {
        let line = match value.selected {
            true => Line::styled(format!(">>> {}", value.name), COMPLETED_TEXT_FG_COLOR),
            false => Line::styled(value.name.clone(), TEXT_FG_COLOR),
        };

        ListItem::new(line)
    }
}
