# Wheel Of Doom

A TUI based name selector. Create a Json file with the names of people you want
to select randomly from, and the wheel of doom will select one

## Features

* No ads
* Blazingly fast due to rust
* Less double selections
* Ability to select people who are misbehaving to tweak the odds

## Upcoming features

* Read json file before spinning the wheel, allowing for editing of the bad name
list at once
* Configure parameters, like speed, times before calling again is allowed, etc

## Building

* run `cargo build --release` to build a release binary. It will be located in `target/release/list_of_names`