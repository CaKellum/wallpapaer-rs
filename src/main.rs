/* objectives that need to happen:
 * --- nice to add features ---
 * supported file type validation
 * error reporting
 */

use curl::easy::Easy;
use std::{
    collections::HashSet,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    sync::Mutex,
    thread, usize,
};
use url::Url;

#[inline(always)]
fn err_out(args: fmt::Arguments<'_>) {
    let _ = io::stderr().write_fmt(args);
}

#[inline(always)]
fn remove_were<T>(vector: &mut HashSet<T>, mut predicate: impl FnMut(&T) -> bool) {
    vector.retain(|item| !predicate(item));
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct RemoteImage {
    name: String,
    link: String,
}

impl RemoteImage {
    const MAX_DOWNLOAD_SIZE: usize = 128 * 1024 * 1024;

    fn validate(&self) -> bool {
        self.validate_name() && self.validate_link()
    }

    fn validate_name(&self) -> bool {
        !&self.name.is_empty()
    }

    fn validate_link(&self) -> bool {
        Url::parse(&self.link).is_ok()
    }

    fn get_image(self, download_path: &str) -> Result<(), io::Error> {
        let mut image_buff: Vec<u8> = Vec::new();

        let mut download_request = Easy::new();
        match download_request.url(&self.link) {
            Ok(_) => {}
            Err(err) => {
                err_out(format_args!("err processing {}", self.link));
                return Err(err.into());
            }
        }
        let _ = download_request.fail_on_error(true);
        let _ = download_request.follow_location(true);

        let mut too_large = false;
        {
            let mut transfer = download_request.transfer();
            let _ = transfer.write_function(|data| {
                if image_buff.len().saturating_add(data.len()) > Self::MAX_DOWNLOAD_SIZE {
                    too_large = true;
                    return Ok(0);
                }
                image_buff.extend_from_slice(data);
                return Ok(data.len());
            });
            match transfer.perform() {
                Ok(_) => {}
                Err(err) => {
                    return Err(err.into());
                }
            };
        }
        if image_buff.is_empty() || too_large {
            image_buff.clear();
            return Ok(());
        }
        let path = download_path.to_owned().to_string() + "/" + &self.name;
        let image_file = OpenOptions::new().write(true).create_new(true).open(&path);
        match image_file?.write_all(&image_buff) {
            Ok(_) => {}
            Err(err) => {
                let _ = fs::remove_file(&path);
                err_out(format_args!("error writing to {path}"));
                return Err(err);
            }
        };
        return Ok(());
    }
}

fn get_config_file(config_path: &str) -> File {
    match File::open(config_path) {
        Ok(file) => file,
        Err(_) => OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(config_path)
            .expect("Failed to create file at {path}"),
    }
}

fn get_download_folder(download_path: &str) -> fs::ReadDir {
    match fs::read_dir(download_path) {
        Ok(dir_iter) => dir_iter,
        Err(err) => {
            match err.kind() {
                std::io::ErrorKind::NotFound => {
                    fs::create_dir(&download_path)
                        .expect("failed to create the wallpapers directory");
                    fs::read_dir(&download_path)
                        .expect("failed to read newly created wallpapers directory")
                }
                // this shouldn't happen unless the user is fucckng around
                std::io::ErrorKind::NotADirectory => panic!(" path is not a directory"),
                _ => panic!("unexpected error accessing downloads path"),
            }
        }
    }
}

fn get_config_path() -> String {
    match std::env::var("WALLPAPER_CONFIG") {
        Ok(path) => path,
        Err(_) => {
            let default_dir_name = ".config/wallpaper.conf";
            let home =
                std::env::var("HOME").expect("you need to set the 'WALLPAPER_CONFIG' env var");
            home + "/" + default_dir_name
        }
    }
}
fn get_download_path() -> String {
    match std::env::var("WALLPAPER_PATH") {
        Ok(path) => path,
        Err(_) => {
            let default_dir_name = ".wallpapers";
            let home = std::env::var("HOME").expect("you need to set the 'WALLPAPER_PATH' env var");
            home + "/" + default_dir_name
        }
    }
}

fn process_config_file() -> Option<HashSet<RemoteImage>> {
    let config_path = get_config_path();
    let config_file = get_config_file(&config_path);
    let buf_config = BufReader::new(config_file);
    let mut named_files: HashSet<RemoteImage> = HashSet::new();

    for line in buf_config.lines().flatten() {
        if let Some((name, link)) = line.split_once("|") {
            let potential_image = RemoteImage {
                name: name.trim().to_string(),
                link: link.trim().to_string(),
            };
            if potential_image.validate() {
                named_files.insert(potential_image);
            } else {
                err_out(format_args!(
                    "{} : {} contains invalid values hence skipping",
                    &potential_image.name, &potential_image.link
                ));
            }
        } else if line.is_empty() {
            err_out(format_args!("empty line found"));
        } else {
            err_out(format_args!("{line} is an invalid entry, skipping for now"));
        }
    }

    return Some(named_files);
}

fn main() {
    let download_path = get_download_path();
    let download_directory = get_download_folder(&download_path);
    let mut named_files = process_config_file().expect("should at least be an empty list");
    for file in download_directory.flatten() {
        let path = file.path();
        if path.is_dir() {
            continue;
        }
        remove_were(&mut named_files, |ri| {
            if let Some(file_name) = path.iter().last()
                && let Some(str_name) = file_name.to_str()
                && str_name == ri.name.as_str()
            {
                println!("skipping {} because it already exists", ri.name);
                return true;
            }
            return false;
        });
    }

    let max_threads = match thread::available_parallelism() {
        Ok(val) => val.get(),
        Err(_) => 4,
    };
    let items = Mutex::new(named_files.into_iter());
    thread::scope(|s| {
        let items = &items;
        for _ in 0..max_threads {
            s.spawn(|| {
                loop {
                    let count = {
                        let items = items.lock().unwrap();
                        items.len()
                    };
                    let item = {
                        let mut items = items.lock().unwrap();
                        items.next()
                    };

                    let Some(item) = item else {
                        break;
                    };
                    let name = item.name.clone();
                    println!("{count} downloading {name}");
                    if let Err(error) = item.get_image(&download_path) {
                        err_out(format_args!("{} failed with error {}", name, error.kind()));
                    }
                }
            });
        }
    });
}
