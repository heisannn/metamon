use anyhow::{bail, Result};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs::File;
use std::io::prelude::*;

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

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let mut url = String::new();
    match args.len() {
        1 => {
            println!("enter url: ");
            std::io::stdin().read_line(&mut url).ok();
            url = url.trim().to_string();
        }
        _ => {
            url = args[1].clone();
        }
    }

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
    } else {
        bail!("music-book.jp または tower.jp のurlを入力してください")
    }

    Ok(())
}
