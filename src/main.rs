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
    let app_result = App::new(people, args.valid_names).run(&mut terminal);
    ratatui::restore();
    app_result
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

fn get_people_list(file_path: &Path) -> anyhow::Result<Vec<Person>> {
    let mut f = File::open(file_path)?;
    let mut buf = String::new();
    f.read_to_string(&mut buf)?;
    // No buf reader, because we want to read directly from disk, so that the
    // bad list can be dynamically updated using a standard text editor
    let parsed: PeopleRawFormat = serde_json5::from_str(&buf)?;
    let mut people = Vec::new();

    for person in parsed.all_names {
        // TODO: fix to be more efficent
        let is_bad = parsed.bad_names.contains(&person);
        let new_person = Person {
            name: person,
            is_bad,
            last_called_idx: Option::None,
            selected: SelectionStatus::Unselected,
        };
        people.push(new_person);
    }

    Result::Ok(people)
}

fn update_people_list(file_path: &Path, people: Vec<Person>) -> anyhow::Result<Vec<Person>> {
    let mut new_people_list = get_people_list(file_path)?;
    for person in &mut new_people_list {
        // TODO: Make this more efficent too
        let old_found = people
            .iter()
            .find(|list_person| person.name == list_person.name);
        if let Some(found_person) = old_found {
            person.last_called_idx = found_person.last_called_idx;
            person.selected = found_person.selected.clone();
        }
    }
    Result::Ok(new_people_list)
}

#[derive(Debug)]
pub struct App {
    people: Vec<Person>,
    people_list_loc: PathBuf,
    people_called: usize,
    exit: bool,
    wheel_rotations_left: usize,
    // No of frames to wait before moving fake selected
    delay_frames: usize,
    internal_counter: usize,
    is_selecting: bool,
}

impl App {
    pub fn new(people: Vec<Person>, people_list_loc: PathBuf) -> App {
        App {
            people,
            people_list_loc,
            exit: false,
            people_called: 0,
            wheel_rotations_left: 0,
            delay_frames: 0,
            internal_counter: 0,
            is_selecting: false,
        }
    }

    fn rotate_wheel(&mut self) {
        self.internal_counter += 1;
        let mut current_idx = self.find_current_selected();
        if self.wheel_rotations_left > 0 {
            if self.internal_counter > self.delay_frames {
                self.internal_counter = 0;
                let mut rng = rand::rng();
                if self.wheel_rotations_left < rng.random_range(0..3) {
                    self.delay_frames += rng.random_range(0..2);
                } else if self.wheel_rotations_left < rng.random_range(0..20)
                    && rng.random_bool(0.5)
                {
                    self.delay_frames += 1;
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
        } else if self.internal_counter > self.delay_frames {
            self.internal_counter = 0;
            self.people[current_idx].selected = SelectionStatus::Selected;
            self.is_selecting = false;
        }
    }

    /// runs the application's main loop until the user quits
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> anyhow::Result<()> {
        while !self.exit {
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_events()?;
            if self.is_selecting {
                self.rotate_wheel();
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
            return Result::Ok(());
        }
        match event::read()? {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event)?
            }
            _ => {}
        };
        Result::Ok(())
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) -> anyhow::Result<()> {
        match key_event.code {
            KeyCode::Char('q') => {
                self.exit();
                Result::Ok(())
            }
            KeyCode::Char('f') => self.spin_wheel_fast(),
            KeyCode::Enter => self.spin_wheel(),
            _ => Result::Ok(()),
        }
    }

    fn exit(&mut self) {
        self.exit = true;
    }
    fn get_new_idx(&self) -> usize {
        let mut rng = rand::rng();
        let random_sample = rand::seq::index::sample_weighted(
            &mut rng,
            self.people.len(),
            |idx| get_weight(&self.people[idx], self.people_called, 5),
            1,
        )
        .expect("get_weight always returns a non negative number")
        .into_vec();
        if random_sample.is_empty() {
            rand::seq::index::sample_weighted(
                &mut rng,
                self.people.len(),
                |idx| get_weight(&self.people[idx], self.people_called, 0),
                1,
            )
            .expect("get_weight always returns a non negative number")
            .into_vec()[0]
        } else {
            random_sample[0]
        }
    }
    fn spin_wheel_fast(&mut self) -> anyhow::Result<()> {
        if self.is_selecting {
            return Result::Ok(());
        }
        let new_list = update_people_list(&self.people_list_loc, self.people.clone())?;
        self.people = new_list;
        self.is_selecting = true;
        let idx = self.get_new_idx();
        let old_idx = self.find_current_selected();
        self.people[old_idx].selected = SelectionStatus::Unselected;
        self.people[idx].selected = SelectionStatus::Selected;
        self.is_selecting = false;
        Result::Ok(())
    }
    fn spin_wheel(&mut self) -> anyhow::Result<()> {
        // Called when the wheel needs to spin
        if self.is_selecting {
            return Result::Ok(());
        }
        let new_list = update_people_list(&self.people_list_loc, self.people.clone())?;
        self.people = new_list;
        self.is_selecting = true;
        let idx = self.get_new_idx();
        // Select a person

        // Update wheel position
        self.people[idx].last_called_idx = Option::Some(self.people_called);
        self.people_called += 1;
        // TODO: Make configurable
        let mut rng = rand::rng();
        let loops = rng.random_range(0..=3);
        let current = self.find_current_selected();
        let to_move = idx.checked_sub(current);
        let finish = if to_move.is_none() {
            self.people.len() + idx - current
        } else {
            idx - current
        };
        let final_size = (loops * self.people.len()) + finish;
        self.wheel_rotations_left = final_size;

        self.delay_frames = 1;
        Result::Ok(())
    }

    fn find_current_selected(&self) -> usize {
        self.people
            .iter()
            .position(|x| x.selected != SelectionStatus::Unselected)
            .unwrap_or(0)
    }
}

fn get_weight(person: &Person, times: usize, before_impossible: usize) -> f64 {
    let mut weight = 1.0;
    if person.last_called_idx.is_some() {
        weight /= 2.0;
        if person
            .last_called_idx
            .is_some_and(|x| x + before_impossible > times)
        {
            weight = 0.0;
        }
    }
    if person.is_bad {
        weight *= 3.0;
    }

    weight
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
            " Spin (Instant) ".into(),
            "<f>".blue().bold(),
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
        let items: Vec<ListItem> = self.people.iter().map(ListItem::from).collect();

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

#[cfg(test)]
mod tests {
    // Note this useful idiom: importing names from outer (for mod tests) scope.
    use super::*;

    fn is_near(n1: f64, n2: f64) -> bool {
        let tolerance = 0.01;
        ((n1 + tolerance) > n2) && ((n1 - tolerance) < n2)
    }


    #[test]
    fn test_get_weight() {
        let test_person = Person {
            name: "Test".to_string(),
            is_bad: false,
            last_called_idx: Option::None,
            selected: SelectionStatus::Unselected,
        };
        let test_person_called = Person {
            name: "Test".to_string(),
            is_bad: false,
            last_called_idx: Option::Some(1),
            selected: SelectionStatus::Unselected,
        };
        let test_person_called_recently = Person {
            name: "Test".to_string(),
            is_bad: false,
            last_called_idx: Option::Some(100),
            selected: SelectionStatus::Unselected,
        };
        let test_person_bad = Person {
            name: "Test".to_string(),
            is_bad: true,
            last_called_idx: Option::None,
            selected: SelectionStatus::Unselected,
        };
        let test_person_called_bad = Person {
            name: "Test".to_string(),
            is_bad: true,
            last_called_idx: Option::Some(1),
            selected: SelectionStatus::Unselected,
        };
        let test_person_called_recently_bad = Person {
            name: "Test".to_string(),
            is_bad: true,
            last_called_idx: Option::Some(100),
            selected: SelectionStatus::Unselected,
        };
        assert!(is_near(get_weight(&test_person, 100, 5), 1.0));
        assert!(is_near(get_weight(&test_person_called, 100, 5), 0.5));
        assert!(is_near(
            get_weight(&test_person_called_recently, 100, 5),
            0.0
        ));
        assert!(is_near(get_weight(&test_person_bad, 100, 5), 3.0));
        assert!(is_near(get_weight(&test_person_called_bad, 100, 5), 1.5));
        assert!(is_near(get_weight(&test_person_called_bad, 4, 5), 0.0));
        assert!(is_near(get_weight(&test_person_called_bad, 3, 5), 0.0));
        assert!(is_near(get_weight(&test_person_called_bad, 3, 5), 0.0));
        assert!(is_near(get_weight(&test_person_called_bad, 5, 5), 0.0));
        assert!(is_near(get_weight(&test_person_called_bad, 6, 5), 1.5));
        assert!(is_near(
            get_weight(&test_person_called_recently_bad, 100, 5),
            0.0
        ));
    }

    #[test]
    fn test_equal_weight() {
        // Setup the app with lots of people
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let mut file_path = PathBuf::new();
        file_path.push(manifest_dir);
        file_path.push("test_uniform.json5");
        let people_list = get_people_list(&file_path).unwrap();

        let mut app  = App::new(people_list, file_path);
        let mut counts: [i32; 50] = [0;50];
        for _ in 0..10_000 {
            app.spin_wheel_fast().unwrap();
            counts[app.find_current_selected()] += 1;
        }
        for count in counts {
            assert!(count < 250);
            assert!(count > 150);

        }
    }
}
