use clap::Parser;
use rand::Rng;
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

use ratatui::{
    buffer::Buffer,
    crossterm::event::{self, poll, Event, KeyCode, KeyEvent, KeyEventKind},
    layout::Rect,
    style::{
        palette::tailwind::{GREEN, RED, SLATE},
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
const SPINNING_COLOR: Color = RED.c500;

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

#[derive(Debug, Clone, PartialEq)]
enum SelectionStatus {
    Unselected,
    FakeSelected,
    Selected,
}

#[derive(Debug, Clone)]
pub struct Person {
    name: String,
    is_bad: bool,
    last_called_idx: Option<usize>,
    selected: SelectionStatus,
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
        if is_bad {
            people.push(Person {
                name: person,
                is_bad: is_bad,
                last_called_idx: Option::None,
                selected: SelectionStatus::FakeSelected,
            });
        } else {
            people.push(Person {
                name: person,
                is_bad: is_bad,
                last_called_idx: Option::None,
                selected: SelectionStatus::Unselected,
            });
        }
    }

    return Result::Ok(people);
}

#[derive(Debug)]
pub struct App {
    people: Vec<Person>,
    people_called: i32,
    exit: bool,
    wheel_rotations_left: usize,
    // No of frames to wait before moving fake selected
    delay_frames: usize,
    internal_conter: usize,
    is_selecting: bool,
}

impl App {
    pub fn new(people: Vec<Person>) -> App {
        App {
            people: people,
            exit: false,
            people_called: 0,
            wheel_rotations_left: 0,
            delay_frames: 0,
            internal_conter: 0,
            is_selecting: false,
        }
    }

    /// runs the application's main loop until the user quits
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> anyhow::Result<()> {
        while !self.exit {
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_events()?;
            if self.is_selecting {
                // eprintln!("Is selecting, state is {self:?}");
                self.internal_conter += 1;
                let mut current_idx = self.find_current_selected();
                if self.wheel_rotations_left > 0 {
                    if self.internal_conter > self.delay_frames {
                        self.internal_conter = 0;
                        let mut rng = rand::rng();
                        if self.wheel_rotations_left < rng.random_range(0..5) {
                            self.delay_frames += rng.random_range(0..3);
                        }
                        else if self.wheel_rotations_left < rng.random_range(0..20){
                            if rng.random_bool(0.5) {

                            self.delay_frames += 1;
                            }
                        }
                        self.people[current_idx].selected = SelectionStatus::Unselected;
                        current_idx += 1;
                        self.wheel_rotations_left -= 1;
                        if current_idx >= self.people.len() {
                            // eprintln!("Resetting idx");
                            current_idx = 0
                        }
                        self.people[current_idx].selected = SelectionStatus::FakeSelected;
                    }
                } else {
                    if self.internal_conter > self.delay_frames {
                        self.internal_conter = 0;
                        self.people[current_idx].selected = SelectionStatus::Selected;
                        self.is_selecting = false;
                    }
                }
            }
        }
        Ok(())
    }

    fn draw(&self, frame: &mut Frame) {
        frame.render_widget(self, frame.area());
    }

    fn handle_events(&mut self) -> anyhow::Result<()> {
        let status = poll(Duration::from_millis(30))?;
        if !status {
            // eprintln!("Polling stopped");
            return Result::Ok(());
        }
        // eprintln!("Before non blocking read");
        match event::read()? {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event)?
            }
            _ => {}
        };
        // eprintln!("After read call");
        Result::Ok(())
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) -> anyhow::Result<()> {
        match key_event.code {
            KeyCode::Char('q') => self.exit(),
            KeyCode::Enter => self.spin_wheel().unwrap(),
            _ => {}
        }
        Result::Ok(())
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    fn spin_wheel(&mut self) -> anyhow::Result<()> {
        // Called when the wheel needs to spin

        // Select a person
        // eprintln!("Starting spinning!");
        self.is_selecting = true;
        let mut rng = rand::rng();
        let idx = rand::seq::index::sample_weighted(
            &mut rng,
            self.people.len(),
            |idx| get_weight(self.people[idx].clone(), self.people_called),
            1,
        )?
        .into_vec()[0];

        // Update wheel position
        self.people[idx].last_called_idx = Option::Some(idx);

        let loops = rng.random_range(2..=5);
        let finish = self.find_current_selected() + self.people.len() - idx;
        let final_size = (loops * self.people.len()) - finish;
        self.wheel_rotations_left = final_size;

        self.delay_frames = 1;
        // eprintln!("Finished spinning, state = {self:?}");
        Result::Ok(())
    }

    fn find_current_selected(&self) -> usize {
        let test = self
            .people
            .iter()
            .position(|x| x.selected != SelectionStatus::Unselected)
            .unwrap_or(0);
        // eprintln!("current is {test}");
        self.people
            .iter()
            .position(|x| x.selected != SelectionStatus::Unselected)
            .unwrap_or(0)
    }
}

fn get_weight(person: Person, times: i32) -> f64 {
    let mut weight = 1.0;
    if person.last_called_idx.is_some() {
        weight /= 0.5;
        if person
            .last_called_idx
            .is_some_and(|x| x + 5 > times.try_into().unwrap())
        {
            weight = 0.0;
        }
    }
    if person.is_bad {
        weight *= 3.0;
    }

    return weight;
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
        let mut block = Block::bordered()
            .title(title.centered())
            .title_bottom(instructions.centered())
            .border_set(border::THICK);
        if self.is_selecting {
            block = block.border_style(SPINNING_COLOR);
        }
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
            SelectionStatus::Selected => {
                Line::styled(format!(">>> {}", value.name), COMPLETED_TEXT_FG_COLOR)
            }
            SelectionStatus::FakeSelected => {
                Line::styled(format!(">>> {}", value.name), TEXT_FG_COLOR)
            }
            SelectionStatus::Unselected => Line::styled(value.name.clone(), TEXT_FG_COLOR),
        };

        ListItem::new(line)
    }
}
