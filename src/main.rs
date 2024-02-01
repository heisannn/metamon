use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use lofty::{read_from_path, Accessor, TagExt, TaggedFileExt};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::fs;
use std::fs::File;
use std::io::prelude::*;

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

fn get_title(fragment: Html, selector: Selector) -> String {
    fragment
        .select(&selector)
        .next()
        .unwrap()
        .text()
        .next()
        .unwrap()
        .trim()
        .to_string()
}

fn get_texts(fragment: Html, selector: Selector) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for element in fragment.select(&selector) {
        //print!("{}: ", song_count);
        for e in element.text() {
            //println!("{}", e.trim());
            texts.push(e.trim().to_string());
        }
    }
    texts
}

fn save_json(str: &String) -> Result<()> {
    let mut file = File::create("songs.json")?;
    file.write_all(str.as_bytes())?;

    Ok(())
}

fn scrape(url: &String) -> Result<Music> {
    let mut songs: Vec<String> = Vec::new();
    let mut artists: Vec<String> = Vec::new();
    let mut album_title: String = String::new();

    if url.contains("tower.jp") {
        let html: String = ureq::get(&url).call()?.into_string()?;

        {
            let fragment = Html::parse_fragment(&html);
            let selector = Selector::parse("div.product-title").unwrap();

            album_title = get_title(fragment, selector);
            println!("{}", album_title);
        }

        {
            let fragment = Html::parse_fragment(&html);
            let selector = Selector::parse("li:nth-child(1) > div:nth-child(1) > div:nth-child(1) > div:nth-child(2) > div:nth-child(2)").unwrap();

            songs = get_texts(fragment, selector);
        }

        {
            let fragment = Html::parse_fragment(&html);
            let selector = Selector::parse(
                "div:nth-child(1) > div:nth-child(2) > div:nth-child(2) > a:nth-child(1)",
            )
            .unwrap();

            artists = get_texts(fragment, selector)
        }

        let mut music = Music {
            album_title: album_title,
            songs: Vec::new(),
        };

        for (track_number, track_title) in songs.iter().enumerate() {
            let song = Song {
                track_number: track_number + 1,
                track_title: track_title.clone(),
                artist_name: artists[track_number].clone(),
            };
            music.songs.push(song);
        }

        let music_json_str: String = serde_json::to_string_pretty(&music).unwrap();
        println!("{}", music_json_str);

        save_json(&music_json_str)?;

        return Ok(music);
    } else if url.contains("music-book.jp") {
        let html: String = ureq::get(&url).call()?.into_string()?;

        {
            let fragment = Html::parse_fragment(&html);
            let selector = Selector::parse("span.title").unwrap();

            album_title = get_title(fragment, selector);
            println!("{}", album_title);
        }

        {
            let fragment = Html::parse_fragment(&html);
            let selector = Selector::parse("span.item-title").unwrap();

            songs = get_texts(fragment, selector);
        }

        {
            let fragment = Html::parse_fragment(&html);
            let selector = Selector::parse(
                "li.list-item a.item-link div.item-wrapper div.item-content span.text-with-icon.mt-10.align-start.-medium span.text.text-black",
            )
            .unwrap();

            artists = get_texts(fragment, selector);
        }

        let mut music = Music {
            album_title: album_title,
            songs: Vec::new(),
        };

        for (track_number, artist_name) in artists.iter().enumerate() {
            let song = Song {
                track_number: track_number + 1,
                track_title: songs[track_number].clone(),
                artist_name: artist_name.clone(),
            };
            music.songs.push(song);
        }

        let music_json_str: String = serde_json::to_string_pretty(&music).unwrap();
        println!("{}", music_json_str);

        save_json(&music_json_str)?;

        return Ok(music);
    } else {
        bail!("music-book.jp または tower.jp のurlを入力してください")
    }
}

fn get_flac_files(path: &String) -> Result<Vec<String>> {
    let mut files: Vec<String> = Vec::new();

    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries {
            if let Ok(entry) = entry {
                let path = entry.path();
                if path.is_file() {
                    if path.extension().unwrap() == "flac" {
                        // let filename = entry.file_name();
                        // println!("{:?}", filename);
                        files.push(path.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }

    Ok(files)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut url = String::new();
    if let Some(album_url) = cli.url.as_deref() {
        url = album_url.to_string();
    } else {
        print!("enter url: ");
        let _ = std::io::stdout().flush();
        std::io::stdin().read_line(&mut url).ok();
        url = url.trim().to_string();
    }

    let music = scrape(&url)?;

    let mut write_track_title = false;
    let mut write_artist_name = false;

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
        _ => {
            return Ok(());
        }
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
        print!("{} ... ", file);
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
        tag.save_to_path(file)
            .expect("ERROR: Failed to write the tag!");
        println!("ok!");
    }

    Ok(())
}
