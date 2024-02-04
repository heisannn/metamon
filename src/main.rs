use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use lofty::{read_from_path, Accessor, TagExt, TaggedFileExt};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::fs;
use std::fs::File;
use std::io::prelude::*;
use std::path::PathBuf;

const SELECTOR_TOWER_TITLE: &str = "div.product-title";
const SELECTOR_TOWER_SONGS: &str =
    "li:nth-child(1) > div:nth-child(1) > div:nth-child(1) > div:nth-child(2) > div:nth-child(2)";
const SELECTOR_TOWER_ARTISTS: &str =
    "div:nth-child(1) > div:nth-child(2) > div:nth-child(2) > a:nth-child(1)";
const SELECTOR_MUSICBOOK_TITLE: &str = "span.title";
const SELECTOR_MUSICBOOK_SONGS: &str = "span.item-title";
const SELECTOR_MUSICBOOK_ARTISTS: &str =
    "li.list-item a.item-link div.item-wrapper div.item-content span.text-with-icon.mt-10.align-start.-medium span.text.text-black";

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[arg(short, long)]
    url: Option<String>,

    #[arg(short, long)]
    folder: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Write Track Title
    Title,
    /// Write Artist Name
    Artist,
    /// Write Track Title and Artist Name
    Both,
    /// Just export songs.json
    Json,
    /// Normalize filename by metadata
    Rename,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Song {
    track_number: usize,
    track_title: String,
    artist_name: String,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Music {
    album_title: String,
    songs: Vec<Song>,
}

fn get_title(fragment: &Html, selector: &Selector) -> String {
    fragment
        .select(selector)
        .next()
        .unwrap()
        .text()
        .next()
        .unwrap()
        .trim()
        .to_string()
}

fn get_texts(fragment: &Html, selector: &Selector) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for element in fragment.select(selector) {
        //print!("{}: ", song_count);
        for e in element.text() {
            //println!("{}", e.trim());
            texts.push(e.trim().to_string());
        }
    }
    texts
}

fn save_json(str: &str) -> Result<()> {
    let mut file = File::create("songs.json")?;
    file.write_all(str.as_bytes())?;

    Ok(())
}

fn scrape(url: &str) -> Result<Music> {
    let songs: Vec<String>;
    let artists: Vec<String>;
    let album_title: String;

    let mut music = Music {
        album_title: String::new(),
        songs: Vec::new(),
    };

    if url.contains("tower.jp") {
        let html: String = ureq::get(url).call()?.into_string()?;
        let fragment = Html::parse_fragment(&html);

        let mut selector = Selector::parse(SELECTOR_TOWER_TITLE).unwrap();
        album_title = get_title(&fragment, &selector);
        println!("{}", album_title);

        selector = Selector::parse(SELECTOR_TOWER_SONGS).unwrap();
        songs = get_texts(&fragment, &selector);

        selector = Selector::parse(SELECTOR_TOWER_ARTISTS).unwrap();
        artists = get_texts(&fragment, &selector);

        for (track_number, track_title) in songs.iter().enumerate() {
            let song = Song {
                track_number: track_number + 1,
                track_title: track_title.clone(),
                artist_name: artists[track_number].clone(),
            };
            music.songs.push(song);
        }

        music.album_title = album_title.clone();
    } else if url.contains("music-book.jp") {
        let html: String = ureq::get(url).call()?.into_string()?;
        let fragment = Html::parse_fragment(&html);

        let mut selector = Selector::parse(SELECTOR_MUSICBOOK_TITLE).unwrap();
        album_title = get_title(&fragment, &selector);
        println!("{}", album_title);

        selector = Selector::parse(SELECTOR_MUSICBOOK_SONGS).unwrap();
        songs = get_texts(&fragment, &selector);

        let selector = Selector::parse(SELECTOR_MUSICBOOK_ARTISTS).unwrap();
        artists = get_texts(&fragment, &selector);

        for (track_number, artist_name) in artists.iter().enumerate() {
            let song = Song {
                track_number: track_number + 1,
                track_title: songs[track_number].clone(),
                artist_name: artist_name.clone(),
            };
            music.songs.push(song);
        }

        music.album_title = album_title.clone();
    } else {
        bail!("music-book.jp または tower.jp のurlを入力してください");
    }

    let music_json_str: String = serde_json::to_string_pretty(&music).unwrap();
    println!("{}", music_json_str);

    save_json(&music_json_str)?;

    Ok(music)
}

fn get_flac_files(path: &String) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = Vec::new();

    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_file() && path.extension().unwrap_or_default() == "flac" {
                files.push(path);
            }
        }
    } else {
        bail!("Failed to read directory!");
    }

    Ok(files)
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let mut write_track_title = false;
    let mut write_artist_name = false;
    let mut auto_rename = false;
    let mut export_json = false;

    match &cli.command {
        Commands::Title => {
            write_track_title = true;
            println!("write track title");
        }
        Commands::Artist => {
            write_artist_name = true;
            println!("write artist name");
        }
        Commands::Both => {
            write_track_title = true;
            write_artist_name = true;
            println!("write track title and artist name");
        }
        Commands::Json => {
            export_json = true;
            println!("export json");
        }
        Commands::Rename => {
            auto_rename = true;
            println!("rename flac by metadata");
        }
        _ => {
            return Ok(());
        }
    }

    let mut music = Music {
        album_title: String::new(),
        songs: Vec::new(),
    };

    if !auto_rename {
        let mut url = String::new();
        if let Some(album_url) = cli.url.as_deref() {
            url = album_url.to_string();
        } else {
            print!("enter url: ");
            let _ = std::io::stdout().flush();
            std::io::stdin().read_line(&mut url).ok();
            url = url.trim().to_string();
        }

        music = scrape(&url)?;
        if music.songs.is_empty() {
            bail!("No songs found!");
        }
    }

    if export_json {
        return Ok(());
    }

    let mut path = String::new();
    if let Some(folder_path) = cli.folder.as_deref() {
        path = folder_path.to_string();
    } else {
        print!("enter flac folder path: ");
        let _ = std::io::stdout().flush();
        std::io::stdin().read_line(&mut path).ok();
        path = path.trim().replace('"', "").to_string();
    }

    let files = get_flac_files(&path)?;
    for (idx, file) in files.iter().enumerate() {
        let filename = file.to_string_lossy().into_owned();

        print!("{} ... ", filename);
        let mut tagged_file = read_from_path(file)?;
        let tag = match tagged_file.primary_tag_mut() {
            Some(primary_tag) => primary_tag,
            // If the "primary" tag doesn't exist, we just grab the
            // first tag we can find. Realistically, a tag reader would likely
            // iterate through the tags to find a suitable one.
            None => tagged_file.first_tag_mut().expect("ERROR: No tags found!"),
        };

        if write_track_title {
            tag.set_title(music.songs[idx].track_title.clone());
        }
        if write_artist_name {
            tag.set_artist(music.songs[idx].artist_name.clone());
        }

        if auto_rename {
            let folder_name = file.parent().unwrap().to_string_lossy().into_owned();

            let new_filename = format!(
                "{}\\{:0>2}. {}.flac",
                folder_name,
                //tag.disk().unwrap_or(1),
                tag.track().unwrap_or_default(),
                sanitize_filename::sanitize(tag.title().unwrap_or_default())
            );
            println!("{}", new_filename);

            fs::rename(filename, new_filename)?;
        } else {
            tag.save_to_path(filename)
                .expect("ERROR: Failed to write the tag!");
        }

        println!("ok!");
    }

    Ok(())
}
